//! Supervised foreground command execution for `helm-cli managed exec`.
//!
//! Runs a command directly as an argv vector (never through a shell) inside an
//! OS supervision boundary (a Windows Job Object with `KILL_ON_JOB_CLOSE`, or a
//! dedicated POSIX process group), forwards termination signals, cleans up only
//! remaining children in that boundary when the primary command exits, and
//! reports when a child escaped supervision.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::Path;

/// Inputs for one supervised command run.
#[derive(Clone, Debug)]
pub struct ExecRequest<'a> {
    pub program: &'a OsStr,
    pub args: &'a [OsString],
    pub env: &'a BTreeMap<String, String>,
    pub cwd: Option<&'a Path>,
    pub session_dir: &'a Path,
}

/// Whether the OS supervision boundary remained intact through cleanup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Supervision {
    /// All processes started inside the supervision boundary have exited or
    /// been terminated.
    Confirmed,
    /// Supervision could not be confirmed (for example, a child broke away
    /// from the job object or process group and is still running).
    Lost(String),
}

/// Outcome of one supervised run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExecOutcome {
    pub exit_code: i32,
    pub supervision: Supervision,
}

/// Seam for running a supervised command (real OS in production, fake in core tests).
pub trait ManagedExecRunner {
    fn run(&self, request: &ExecRequest<'_>) -> io::Result<ExecOutcome>;
}

/// Real OS implementation backed by a Windows Job Object or POSIX process group.
#[derive(Clone, Copy, Debug, Default)]
pub struct OsManagedExecRunner;

impl ManagedExecRunner for OsManagedExecRunner {
    fn run(&self, request: &ExecRequest<'_>) -> io::Result<ExecOutcome> {
        run_supervised(request)
    }
}

fn path_inside(candidate: &Path, session_dir: &Path) -> bool {
    if candidate.starts_with(session_dir) {
        return true;
    }
    #[cfg(windows)]
    {
        let cand_canon = dunce::canonicalize(candidate).ok();
        let sess_canon = dunce::canonicalize(session_dir).ok();
        if let (Some(c), Some(s)) = (cand_canon, sess_canon) {
            return c.starts_with(s);
        }
    }
    #[cfg(not(windows))]
    {
        let cand_canon = std::fs::canonicalize(candidate).ok();
        let sess_canon = std::fs::canonicalize(session_dir).ok();
        if let (Some(c), Some(s)) = (cand_canon, sess_canon) {
            return c.starts_with(s);
        }
    }
    false
}

#[cfg(windows)]
mod native {
    use super::*;
    use std::collections::HashSet;
    use std::mem::{size_of, size_of_val};
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant, SystemTime};

    use windows_sys::Win32::Foundation::{ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Console::{
        SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_CLOSE_EVENT, CTRL_C_EVENT,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, Thread32First, Thread32Next,
        PROCESSENTRY32W, TH32CS_SNAPPROCESS, TH32CS_SNAPTHREAD, THREADENTRY32,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob,
        JobObjectBasicAccountingInformation, JobObjectBasicProcessIdList,
        JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
        TerminateJobObject, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
        JOBOBJECT_BASIC_PROCESS_ID_LIST, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::Threading::{
        GetProcessIdOfThread, OpenThread, ResumeThread, CREATE_SUSPENDED,
        THREAD_QUERY_LIMITED_INFORMATION, THREAD_SUSPEND_RESUME,
    };

    use crate::process_identity;
    use crate::process_probe::{OsProcessProbe, ProcessProbe};

    const TERMINATE_WAIT_LIMIT: Duration = Duration::from_secs(5);
    const CTRL_INTERRUPTED_EXIT_CODE: i32 = 130;

    static ACTIVE_JOBS: OnceLock<Mutex<Vec<usize>>> = OnceLock::new();
    static CTRL_SIGNALLED: AtomicBool = AtomicBool::new(false);

    fn active_jobs() -> &'static Mutex<Vec<usize>> {
        ACTIVE_JOBS.get_or_init(|| Mutex::new(Vec::new()))
    }

    unsafe extern "system" fn console_ctrl_handler(ctrl_type: u32) -> i32 {
        if matches!(
            ctrl_type,
            CTRL_C_EVENT | CTRL_BREAK_EVENT | CTRL_CLOSE_EVENT
        ) {
            CTRL_SIGNALLED.store(true, Ordering::Release);
            if let Ok(jobs) = active_jobs().lock() {
                for &raw in jobs.iter() {
                    // SAFETY: registered job handles stay open until their guard drops.
                    unsafe {
                        let _ =
                            TerminateJobObject(raw as *mut _, CTRL_INTERRUPTED_EXIT_CODE as u32);
                    }
                }
            }
            return 1;
        }
        0
    }

    struct CtrlGuard {
        raw_job: usize,
        registered: bool,
    }

    impl CtrlGuard {
        fn install(job: &OwnedHandle) -> Self {
            CTRL_SIGNALLED.store(false, Ordering::Release);
            let raw_job = job.as_raw_handle() as usize;
            let first = {
                let mut jobs = active_jobs()
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner());
                let was_empty = jobs.is_empty();
                jobs.push(raw_job);
                was_empty
            };
            let registered = if first {
                // SAFETY: `console_ctrl_handler` matches `PHANDLER_ROUTINE`.
                unsafe { SetConsoleCtrlHandler(Some(console_ctrl_handler), 1) != 0 }
            } else {
                false
            };
            Self {
                raw_job,
                registered,
            }
        }
    }

    impl Drop for CtrlGuard {
        fn drop(&mut self) {
            let became_empty = {
                let mut jobs = active_jobs()
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner());
                if let Some(pos) = jobs.iter().position(|&h| h == self.raw_job) {
                    jobs.swap_remove(pos);
                }
                jobs.is_empty()
            };
            if self.registered && became_empty {
                // SAFETY: balances the `SetConsoleCtrlHandler(..., 1)` call above.
                unsafe {
                    let _ = SetConsoleCtrlHandler(Some(console_ctrl_handler), 0);
                }
            }
        }
    }

    pub(super) fn run_supervised(request: &ExecRequest<'_>) -> io::Result<ExecOutcome> {
        run_with_limits(request, false)
    }

    #[cfg(test)]
    pub(super) fn run_supervised_allow_breakaway(
        request: &ExecRequest<'_>,
    ) -> io::Result<ExecOutcome> {
        run_with_limits(request, true)
    }

    fn run_with_limits(
        request: &ExecRequest<'_>,
        allow_breakaway: bool,
    ) -> io::Result<ExecOutcome> {
        // SAFETY: null arguments create a private, non-inheritable job object.
        let job = unsafe { CreateJobObjectW(null(), null()) };
        if job.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `CreateJobObjectW` returned a fresh owned handle.
        let job = unsafe { OwnedHandle::from_raw_handle(job) };

        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | if allow_breakaway {
                JOB_OBJECT_LIMIT_BREAKAWAY_OK
            } else {
                0
            };
        // SAFETY: `job` is open and `limits` is initialized with its exact byte size.
        let configured = unsafe {
            SetInformationJobObject(
                job.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of_val(&limits) as u32,
            )
        };
        if configured == 0 {
            return Err(io::Error::last_os_error());
        }

        let mut command = Command::new(request.program);
        command
            .args(request.args)
            .envs(request.env)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .creation_flags(CREATE_SUSPENDED);
        if let Some(cwd) = request.cwd {
            command.current_dir(cwd);
        }

        let started_floor = SystemTime::now()
            .checked_sub(Duration::from_secs(2))
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let mut child = command.spawn()?;
        let child_pid = child.id();

        // SAFETY: `job` and `child` handles remain open across the call.
        let assigned =
            unsafe { AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) } != 0;
        let mut supervision_issues: Vec<String> = Vec::new();
        if !assigned {
            let assign_err = io::Error::last_os_error();
            let _ = child.kill();
            let _ = child.wait();
            return Err(assign_err);
        }

        let mut in_job: i32 = 0;
        // SAFETY: `child` and `job` handles are open and `in_job` is valid.
        if unsafe { IsProcessInJob(child.as_raw_handle(), job.as_raw_handle(), &mut in_job) } == 0
            || in_job == 0
        {
            supervision_issues.push("primary command is not contained in the job object".into());
        }

        if let Err(error) = resume_initial_thread(child_pid) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }

        let _ctrl_guard = CtrlGuard::install(&job);
        let status = child.wait()?;
        let exit_code = if CTRL_SIGNALLED.load(Ordering::Acquire) {
            status.code().unwrap_or(CTRL_INTERRUPTED_EXIT_CODE)
        } else {
            status.code().unwrap_or(1)
        };

        // Snapshot PIDs currently in the job before terminating it so we can
        // also spot grandchildren that broke away from an in-job descendant.
        let mut tracked_parents = query_job_pids(&job);
        tracked_parents.insert(child_pid);

        // Terminate only processes remaining inside our private job object.
        // SAFETY: `job` handle stays open for the call.
        let _ = unsafe { TerminateJobObject(job.as_raw_handle(), 1) };
        if !wait_job_empty(&job, TERMINATE_WAIT_LIMIT) {
            supervision_issues.push(
                "one or more child processes remained active in the job after termination".into(),
            );
        }

        // Detect any process that broke away from our job (still alive with a
        // parent PID from this run and created at/after launch, or still holding
        // its working directory / executable inside the session folder).
        let escaped =
            detect_escaped_processes(&tracked_parents, started_floor, request.session_dir);
        if !escaped.is_empty() {
            let pids = escaped
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            supervision_issues.push(format!(
                "child process(es) {pids} escaped the job object and remained running"
            ));
        }

        let supervision = if supervision_issues.is_empty() {
            Supervision::Confirmed
        } else {
            Supervision::Lost(supervision_issues.join("; "))
        };
        Ok(ExecOutcome {
            exit_code,
            supervision,
        })
    }

    fn query_job_pids(job: &OwnedHandle) -> HashSet<u32> {
        let mut capacity = 64usize;
        for _ in 0..4 {
            let bytes = size_of::<JOBOBJECT_BASIC_PROCESS_ID_LIST>()
                + capacity.saturating_mul(size_of::<usize>());
            let mut buffer = vec![0u8; bytes];
            let mut returned = 0u32;
            // SAFETY: `buffer` is properly allocated and at least header-sized;
            // Windows writes `JOBOBJECT_BASIC_PROCESS_ID_LIST` into it.
            let ok = unsafe {
                QueryInformationJobObject(
                    job.as_raw_handle(),
                    JobObjectBasicProcessIdList,
                    buffer.as_mut_ptr().cast(),
                    buffer.len() as u32,
                    &mut returned,
                )
            };
            if ok != 0 {
                // SAFETY: `buffer` holds a valid initialized header followed by
                // `NumberOfProcessIdsInList` `usize` entries.
                let header =
                    unsafe { &*(buffer.as_ptr().cast::<JOBOBJECT_BASIC_PROCESS_ID_LIST>()) };
                let count = header.NumberOfProcessIdsInList as usize;
                let mut pids = HashSet::with_capacity(count);
                let list_ptr = std::ptr::addr_of!(header.ProcessIdList) as *const usize;
                for i in 0..count {
                    // SAFETY: Windows reported `count` entries fitting inside `buffer`.
                    let pid = unsafe { *list_ptr.add(i) };
                    if let Ok(pid) = u32::try_from(pid) {
                        pids.insert(pid);
                    }
                }
                return pids;
            }
            capacity = capacity.saturating_mul(4);
        }
        HashSet::new()
    }

    fn wait_job_empty(job: &OwnedHandle, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            let mut accounting = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
            // SAFETY: `job` is open and `accounting` is an initialized buffer.
            let ok = unsafe {
                QueryInformationJobObject(
                    job.as_raw_handle(),
                    JobObjectBasicAccountingInformation,
                    (&mut accounting as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),
                    size_of_val(&accounting) as u32,
                    null_mut(),
                )
            };
            if ok == 0 {
                return false;
            }
            if accounting.ActiveProcesses == 0 {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn detect_escaped_processes(
        tracked_parents: &HashSet<u32>,
        started_floor: SystemTime,
        session_dir: &Path,
    ) -> Vec<u32> {
        let mut escaped = HashSet::new();
        let self_pid = std::process::id();

        // 1. Check live processes whose recorded parent PID belonged to this
        //    exec run and whose start time is at or after launch.
        // SAFETY: `TH32CS_SNAPPROCESS` takes no process parameter.
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot != INVALID_HANDLE_VALUE {
            // SAFETY: valid handle returned by `CreateToolhelp32Snapshot`.
            let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
            let mut entry = PROCESSENTRY32W {
                dwSize: size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            // SAFETY: `entry.dwSize` is initialized and `snapshot` is open.
            let mut has_entry = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) };
            while has_entry != 0 {
                let pid = entry.th32ProcessID;
                let ppid = entry.th32ParentProcessID;
                if pid != 0 && pid != self_pid && tracked_parents.contains(&ppid) {
                    let started_after = process_identity::start_time(pid)
                        .is_none_or(|started| started >= started_floor);
                    if started_after {
                        escaped.insert(pid);
                    }
                }
                entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
                // SAFETY: `snapshot` stays open.
                has_entry = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) };
            }
        }

        // 2. Also check whether any live process still has its working
        //    directory or executable inside the session directory.
        if let Ok(probe) = OsProcessProbe.snapshot() {
            for proc in probe.processes {
                if proc.pid == self_pid {
                    continue;
                }
                let in_session = proc
                    .cwd
                    .as_deref()
                    .is_some_and(|cwd| path_inside(cwd, session_dir))
                    || proc
                        .executable
                        .as_deref()
                        .is_some_and(|exe| path_inside(exe, session_dir));
                if in_session {
                    escaped.insert(proc.pid);
                }
            }
        }

        let mut list: Vec<u32> = escaped.into_iter().collect();
        list.sort_unstable();
        list
    }

    fn resume_initial_thread(pid: u32) -> io::Result<()> {
        // SAFETY: `TH32CS_SNAPTHREAD` takes no process parameter.
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: valid handle returned by `CreateToolhelp32Snapshot`.
        let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
        let mut entry = THREADENTRY32 {
            dwSize: size_of::<THREADENTRY32>() as u32,
            ..Default::default()
        };
        // SAFETY: `entry.dwSize` is initialized and `snapshot` is open.
        let mut found = unsafe { Thread32First(snapshot.as_raw_handle(), &mut entry) };
        while found != 0 {
            if entry.th32OwnerProcessID == pid {
                // SAFETY: `OpenThread` accepts the thread id from the snapshot.
                let thread = unsafe {
                    OpenThread(
                        THREAD_SUSPEND_RESUME | THREAD_QUERY_LIMITED_INFORMATION,
                        0,
                        entry.th32ThreadID,
                    )
                };
                if thread.is_null() {
                    return Err(io::Error::last_os_error());
                }
                // SAFETY: `OpenThread` returned an owned handle.
                let thread = unsafe { OwnedHandle::from_raw_handle(thread) };
                // SAFETY: verify ownership before resuming.
                if unsafe { GetProcessIdOfThread(thread.as_raw_handle()) } != pid {
                    return Err(io::Error::other("initial exec thread changed ownership"));
                }
                // SAFETY: thread belongs to the suspended child.
                return if unsafe { ResumeThread(thread.as_raw_handle()) } == u32::MAX {
                    Err(io::Error::last_os_error())
                } else {
                    Ok(())
                };
            }
            entry.dwSize = size_of::<THREADENTRY32>() as u32;
            // SAFETY: `snapshot` stays open.
            found = unsafe { Thread32Next(snapshot.as_raw_handle(), &mut entry) };
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) {
            return Err(io::Error::other("cannot find the suspended exec thread"));
        }
        Err(error)
    }
}

#[cfg(unix)]
mod native {
    use super::*;
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::time::{Duration, Instant};

    use crate::process_probe::{OsProcessProbe, ProcessProbe};

    static ACTIVE_PGID: AtomicI32 = AtomicI32::new(0);

    extern "C" fn forward_signal(sig: libc::c_int) {
        let pgid = ACTIVE_PGID.load(Ordering::Acquire);
        if pgid > 0 {
            // SAFETY: `killpg` is async-signal-safe per POSIX.
            unsafe {
                let _ = libc::killpg(pgid, sig);
            }
        }
    }

    struct SignalGuard {
        prev_int: libc::sigaction,
        prev_term: libc::sigaction,
    }

    impl SignalGuard {
        fn install(pgid: libc::pid_t) -> io::Result<Self> {
            ACTIVE_PGID.store(pgid, Ordering::Release);
            let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
            action.sa_sigaction = forward_signal as usize;
            action.sa_flags = 0;
            // SAFETY: initializes an empty signal mask.
            unsafe { libc::sigemptyset(&mut action.sa_mask) };

            let mut prev_int: libc::sigaction = unsafe { std::mem::zeroed() };
            let mut prev_term: libc::sigaction = unsafe { std::mem::zeroed() };
            // SAFETY: valid `sigaction` structs and signal numbers.
            if unsafe { libc::sigaction(libc::SIGINT, &action, &mut prev_int) } != 0 {
                ACTIVE_PGID.store(0, Ordering::Release);
                return Err(io::Error::last_os_error());
            }
            if unsafe { libc::sigaction(libc::SIGTERM, &action, &mut prev_term) } != 0 {
                unsafe {
                    let _ = libc::sigaction(libc::SIGINT, &prev_int, std::ptr::null_mut());
                }
                ACTIVE_PGID.store(0, Ordering::Release);
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                prev_int,
                prev_term,
            })
        }
    }

    impl Drop for SignalGuard {
        fn drop(&mut self) {
            ACTIVE_PGID.store(0, Ordering::Release);
            // SAFETY: restores the previous signal handlers recorded at install.
            unsafe {
                let _ = libc::sigaction(libc::SIGINT, &self.prev_int, std::ptr::null_mut());
                let _ = libc::sigaction(libc::SIGTERM, &self.prev_term, std::ptr::null_mut());
            }
        }
    }

    pub(super) fn run_supervised(request: &ExecRequest<'_>) -> io::Result<ExecOutcome> {
        let mut command = Command::new(request.program);
        command
            .args(request.args)
            .envs(request.env)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
        if let Some(cwd) = request.cwd {
            command.current_dir(cwd);
        }
        // SAFETY: `setpgid(0, 0)` is async-signal-safe and places the child in
        // a dedicated process group before `exec`.
        unsafe {
            command.pre_exec(|| {
                if libc::setpgid(0, 0) == 0 {
                    Ok(())
                } else {
                    Err(io::Error::last_os_error())
                }
            });
        }
        let mut child = command.spawn()?;
        let pgid = child.id() as libc::pid_t;
        let _signal_guard = SignalGuard::install(pgid).ok();

        let status = child.wait()?;
        let exit_code = status
            .code()
            .unwrap_or_else(|| status.signal().map_or(1, |sig| 128 + sig));

        let mut supervision_issues: Vec<String> = Vec::new();
        if !stop_process_group(pgid) {
            supervision_issues.push(
                "one or more processes remained in the process group after termination".into(),
            );
        }

        // Check whether an escaped process (e.g. via `setsid`) still has its
        // working directory or executable inside the session directory.
        if let Ok(probe) = OsProcessProbe.snapshot() {
            let self_pid = std::process::id();
            let escaped: Vec<u32> = probe
                .processes
                .into_iter()
                .filter(|proc| {
                    proc.pid != self_pid
                        && (proc
                            .cwd
                            .as_deref()
                            .is_some_and(|cwd| path_inside(cwd, request.session_dir))
                            || proc
                                .executable
                                .as_deref()
                                .is_some_and(|exe| path_inside(exe, request.session_dir)))
                })
                .map(|proc| proc.pid)
                .collect();
            if !escaped.is_empty() {
                let pids = escaped
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                supervision_issues.push(format!(
                    "child process(es) {pids} escaped the process group and remained running"
                ));
            }
        }

        let supervision = if supervision_issues.is_empty() {
            Supervision::Confirmed
        } else {
            Supervision::Lost(supervision_issues.join("; "))
        };
        Ok(ExecOutcome {
            exit_code,
            supervision,
        })
    }

    fn stop_process_group(pgid: libc::pid_t) -> bool {
        if !group_alive(pgid) {
            return true;
        }
        // SAFETY: `pgid` was created exclusively for this supervised run.
        unsafe {
            let _ = libc::killpg(pgid, libc::SIGTERM);
        }
        if wait_group_empty(pgid, Duration::from_millis(500)) {
            return true;
        }
        // SAFETY: escalate to `SIGKILL` for stubborn leftover children in `pgid`.
        unsafe {
            let _ = libc::killpg(pgid, libc::SIGKILL);
        }
        wait_group_empty(pgid, Duration::from_secs(2))
    }

    fn group_alive(pgid: libc::pid_t) -> bool {
        // SAFETY: signal 0 probes group existence without delivering a signal.
        if unsafe { libc::killpg(pgid, 0) } == 0 {
            return true;
        }
        io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
    }

    fn wait_group_empty(pgid: libc::pid_t, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if !group_alive(pgid) {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(not(any(windows, unix)))]
mod native {
    use super::*;

    pub(super) fn run_supervised(_request: &ExecRequest<'_>) -> io::Result<ExecOutcome> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "supervised execution is unavailable on this platform",
        ))
    }
}

fn run_supervised(request: &ExecRequest<'_>) -> io::Result<ExecOutcome> {
    native::run_supervised(request)
}

#[cfg(all(test, windows))]
fn run_supervised_allow_breakaway(request: &ExecRequest<'_>) -> io::Result<ExecOutcome> {
    native::run_supervised_allow_breakaway(request)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::process::{Child, Command, Stdio};

    struct KillOnDrop(Option<Child>);

    impl Drop for KillOnDrop {
        fn drop(&mut self) {
            if let Some(mut child) = self.0.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    #[cfg(windows)]
    fn process_alive(pid: u32) -> bool {
        use windows::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
        use windows::Win32::System::Threading::{
            OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
        };
        // SAFETY: `OpenProcess` returns a handle we close before returning.
        unsafe {
            let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else {
                return false;
            };
            let alive = WaitForSingleObject(handle, 0) == WAIT_TIMEOUT;
            let _ = CloseHandle(handle);
            alive
        }
    }

    #[cfg(windows)]
    fn kill_pid(pid: u32) {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{
            OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
            PROCESS_TERMINATE,
        };
        // SAFETY: test cleanup for an explicitly spawned breakaway child.
        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
                let _ = TerminateProcess(handle, 1);
                let _ = WaitForSingleObject(handle, 5_000);
                let _ = CloseHandle(handle);
            }
        }
    }

    #[cfg(unix)]
    fn process_alive(pid: u32) -> bool {
        // SAFETY: signal 0 probes process existence without delivering a signal.
        unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
    }

    #[test]
    fn exec_propagates_exit_code_env_and_argv_without_shell() {
        if let Ok(out_file) = std::env::var("HELM_TEST_ARGV_OUT_FILE") {
            let marker = std::env::var("HELM_TEST_MARKER").unwrap_or_default();
            let raw_args: Vec<String> = std::env::args().skip(1).collect();
            let payload = format!("{}|{}", raw_args.join("\n"), marker);
            fs::write(&out_file, payload).expect("write argv probe output");
            std::process::exit(3);
        }

        let dir = tempfile::tempdir().unwrap();
        let out_file = dir.path().join("arg.txt");
        let literal_arg = "alpha & echo INJECTED | %HELM_TEST_MARKER% ; $(whoami)";
        let exe = std::env::current_exe().expect("current test exe");
        let mut env = BTreeMap::new();
        env.insert("HELM_TEST_MARKER".into(), "from-session".into());
        env.insert(
            "HELM_TEST_ARGV_OUT_FILE".into(),
            out_file.to_string_lossy().into(),
        );
        let args = vec![
            OsString::from("--exact"),
            OsString::from(
                "managed_exec::tests::exec_propagates_exit_code_env_and_argv_without_shell",
            ),
            OsString::from("--"),
            OsString::from(literal_arg),
        ];

        let request = ExecRequest {
            program: exe.as_os_str(),
            args: &args,
            env: &env,
            cwd: Some(dir.path()),
            session_dir: dir.path(),
        };
        let outcome = OsManagedExecRunner.run(&request).expect("exec should run");
        assert_eq!(outcome.exit_code, 3);
        assert_eq!(outcome.supervision, Supervision::Confirmed);
        let recorded = fs::read_to_string(&out_file).expect("child output file");
        assert!(
            recorded.ends_with(&format!("\n{literal_arg}|from-session")),
            "expected literal argv and session env without shell expansion, got: {recorded:?}"
        );
    }

    #[test]
    fn exec_cleans_up_leftover_child_and_leaves_unrelated_process_running() {
        let dir = tempfile::tempdir().unwrap();
        let child_pid_file = dir.path().join("child.pid");

        #[cfg(windows)]
        let unrelated = KillOnDrop(Some(
            Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "Start-Sleep -Seconds 60",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("spawn unrelated process"),
        ));
        #[cfg(unix)]
        let unrelated = KillOnDrop(Some(
            Command::new("/bin/sleep")
                .arg("60")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("spawn unrelated process"),
        ));
        let unrelated_pid = unrelated.0.as_ref().unwrap().id();
        assert!(process_alive(unrelated_pid));

        let mut env = BTreeMap::new();
        env.insert(
            "HELM_CHILD_PID_FILE".into(),
            child_pid_file.to_string_lossy().into(),
        );

        #[cfg(windows)]
        let (program, args) = (
            OsString::from("powershell.exe"),
            vec![
                OsString::from("-NoProfile"),
                OsString::from("-NonInteractive"),
                OsString::from("-Command"),
                OsString::from(
                    "$c = Start-Process -FilePath powershell.exe -ArgumentList '-NoProfile -NonInteractive -Command Start-Sleep -Seconds 60' -WindowStyle Hidden -PassThru; Set-Content -LiteralPath $env:HELM_CHILD_PID_FILE -Value $c.Id -NoNewline; exit 0",
                ),
            ],
        );
        #[cfg(unix)]
        let (program, args) = (
            OsString::from("/bin/sh"),
            vec![
                OsString::from("-c"),
                OsString::from("sleep 60 </dev/null >/dev/null 2>&1 & printf '%s' \"$!\" > \"$HELM_CHILD_PID_FILE\"; exit 0"),
            ],
        );

        let request = ExecRequest {
            program: &program,
            args: &args,
            env: &env,
            cwd: Some(dir.path()),
            session_dir: dir.path(),
        };
        let outcome = OsManagedExecRunner.run(&request).expect("exec should run");
        assert_eq!(outcome.exit_code, 0);
        assert_eq!(outcome.supervision, Supervision::Confirmed);

        let child_pid: u32 = fs::read_to_string(&child_pid_file)
            .expect("child pid file")
            .trim()
            .parse()
            .expect("numeric pid");
        assert!(
            !process_alive(child_pid),
            "leftover child {child_pid} must be stopped when managed exec ends"
        );
        assert!(
            process_alive(unrelated_pid),
            "unrelated process {unrelated_pid} must remain untouched"
        );
    }

    #[cfg(windows)]
    #[test]
    fn exec_detects_breakaway_child_and_reports_supervision_lost() {
        // When invoked as the helper subprocess, spawn a sleeping grandchild
        // with CREATE_BREAKAWAY_FROM_JOB, record its PID, and exit 0.
        if let Ok(pid_file) = std::env::var("HELM_TEST_BREAKAWAY_PID_FILE") {
            use std::os::windows::process::CommandExt;
            use windows_sys::Win32::System::Threading::{
                CREATE_BREAKAWAY_FROM_JOB, CREATE_NO_WINDOW,
            };
            // Intentionally left running until the parent test kills it via `kill_pid`
            // after asserting breakaway detection.
            #[allow(clippy::zombie_processes)]
            let child = Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    "Start-Sleep -Seconds 60",
                ])
                .creation_flags(CREATE_BREAKAWAY_FROM_JOB | CREATE_NO_WINDOW)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("spawn breakaway grandchild");
            fs::write(&pid_file, child.id().to_string()).expect("write breakaway pid");
            return;
        }

        let dir = tempfile::tempdir().unwrap();
        let pid_file = dir.path().join("escaped.pid");
        let exe = std::env::current_exe().expect("current test exe");
        let mut env = BTreeMap::new();
        env.insert(
            "HELM_TEST_BREAKAWAY_PID_FILE".into(),
            pid_file.to_string_lossy().into(),
        );
        let args = vec![
            OsString::from("--exact"),
            OsString::from(
                "managed_exec::tests::exec_detects_breakaway_child_and_reports_supervision_lost",
            ),
            OsString::from("--nocapture"),
        ];
        let request = ExecRequest {
            program: exe.as_os_str(),
            args: &args,
            env: &env,
            cwd: Some(dir.path()),
            session_dir: dir.path(),
        };
        let outcome = run_supervised_allow_breakaway(&request).expect("breakaway run");
        let escaped_pid: u32 = fs::read_to_string(&pid_file)
            .expect("escaped pid file")
            .trim()
            .parse()
            .expect("numeric escaped pid");
        let alive_after = process_alive(escaped_pid);
        kill_pid(escaped_pid);

        assert!(
            alive_after,
            "breakaway child must have survived job termination"
        );
        assert!(
            matches!(outcome.supervision, Supervision::Lost(ref reason) if !reason.is_empty()),
            "expected Supervision::Lost on breakaway, got {:?}",
            outcome.supervision
        );
    }
}
