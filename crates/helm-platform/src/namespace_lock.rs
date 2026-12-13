//! Cross-process serialization of Helm's short local mutation sections on
//! Windows — the counterpart of the `flock` on `/` the Linux and macOS local
//! provider takes.
//!
//! A named mutex in the session namespace (`Local\`) covers every Helm process
//! of the logged-on user. A process that dies while holding it abandons it, and
//! the next waiter acquires it, just as a dead process releases its `flock`.

use std::ffi::c_void;
use std::io;
use std::sync::atomic::{AtomicIsize, Ordering};

use windows::core::w;
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::System::Threading::{
    CreateMutexW, ReleaseMutex, WaitForSingleObject, INFINITE,
};

/// Process-wide cached handle to `Local\helm-local-namespace-v1`.
///
/// Reusing one kernel handle avoids a `CreateMutexW` + `CloseHandle` pair on
/// every local publish, delete, mkdir, and rename while preserving identical
/// cross-process and cross-thread mutual exclusion and abandoned-mutex recovery.
static CACHED_MUTEX_HANDLE: AtomicIsize = AtomicIsize::new(0);

fn mutex_handle() -> io::Result<HANDLE> {
    let existing = CACHED_MUTEX_HANDLE.load(Ordering::Acquire);
    if existing != 0 {
        return Ok(HANDLE(existing as *mut c_void));
    }
    // SAFETY: the name is a static NUL-terminated wide string; default
    // security attributes; the returned handle is cached for the process lifetime
    // or closed immediately if another thread won the race.
    let created = unsafe { CreateMutexW(None, false, w!(r"Local\helm-local-namespace-v1")) }
        .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xffff))?;
    let raw = created.0 as isize;
    match CACHED_MUTEX_HANDLE.compare_exchange(0, raw, Ordering::AcqRel, Ordering::Acquire) {
        Ok(_) => Ok(created),
        Err(winner) => {
            // SAFETY: `created` was not published and is owned exclusively here.
            unsafe {
                let _ = CloseHandle(created);
            }
            Ok(HANDLE(winner as *mut c_void))
        }
    }
}

/// Holds the namespace lock until dropped. Not `Send`: a Windows mutex is
/// owned by the thread that acquired it and only that thread may release it.
#[derive(Debug)]
pub struct NamespaceLock {
    handle: HANDLE,
}

/// Acquire the lock, calling `on_contention` once if another holder makes this
/// call wait.
pub fn acquire(on_contention: impl FnOnce()) -> io::Result<NamespaceLock> {
    let handle = mutex_handle()?;
    // SAFETY: `handle` is the live process-wide mutex handle.
    let mut waited = unsafe { WaitForSingleObject(handle, 0) };
    if waited == WAIT_TIMEOUT {
        on_contention();
        // SAFETY: as above.
        waited = unsafe { WaitForSingleObject(handle, INFINITE) };
    }
    if waited == WAIT_OBJECT_0 || waited == WAIT_ABANDONED {
        return Ok(NamespaceLock { handle });
    }
    Err(io::Error::last_os_error())
}

impl Drop for NamespaceLock {
    fn drop(&mut self) {
        // SAFETY: this thread acquired the process-wide mutex in `acquire` and
        // releases it exactly once on drop.
        unsafe {
            let _ = ReleaseMutex(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    /// A second holder waits for the first and reports the contention.
    #[test]
    fn a_second_acquirer_waits_and_reports_contention() {
        let first = super::acquire(|| {}).expect("first acquire");
        let (tx, rx) = mpsc::channel();
        let waiter = std::thread::spawn(move || {
            let contention = tx.clone();
            let lock = super::acquire(move || contention.send("contended").expect("send"))
                .expect("second acquire");
            tx.send("acquired").expect("send");
            drop(lock);
        });
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(30))
                .expect("contention"),
            "contended"
        );
        drop(first);
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(30)).expect("acquired"),
            "acquired"
        );
        waiter.join().expect("waiter");
    }
}
