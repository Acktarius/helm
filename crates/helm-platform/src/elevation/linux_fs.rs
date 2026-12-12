use super::*;
use libc::{
    fchmod, fchown, futimens, geteuid, mkdirat, open_how, openat, syscall, timespec, unlinkat,
    SYS_openat2, SYS_renameat2, AT_REMOVEDIR, ELOOP, ENOSYS, EXDEV, O_CLOEXEC, O_CREAT,
    O_DIRECTORY, O_EXCL, O_NOFOLLOW, O_PATH, O_RDONLY, O_WRONLY, RENAME_NOREPLACE,
    RESOLVE_NO_MAGICLINKS, RESOLVE_NO_SYMLINKS, RESOLVE_NO_XDEV, UTIME_OMIT,
};
use std::ffi::{CStr, CString};
use std::os::{
    fd::{AsRawFd, FromRawFd},
    unix::fs::MetadataExt,
};

fn leaf(name: &str) -> Result<CString> {
    CString::new(name).map_err(|_| changed("name"))
}
fn checked(rc: i32) -> Result<()> {
    if rc < 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(())
}
pub(super) fn root(path: &Path) -> Result<File> {
    Ok(File::open(path)?)
}

fn relative(parent: &File, name: &CStr, flags: i32, mode: u32) -> Result<File> {
    // SAFETY: open_how is a plain integer structure. Zero initializes reserved fields.
    let mut how: open_how = unsafe { std::mem::zeroed() };
    how.flags = (flags | O_CLOEXEC | O_NOFOLLOW) as u64;
    how.mode = mode.into();
    how.resolve = RESOLVE_NO_XDEV | RESOLVE_NO_MAGICLINKS | RESOLVE_NO_SYMLINKS;
    // SAFETY: parent and the NUL-terminated leaf remain live and how has the kernel ABI.
    let mut fd = unsafe {
        syscall(
            SYS_openat2,
            parent.as_raw_fd(),
            name.as_ptr(),
            &how,
            std::mem::size_of::<open_how>(),
        )
    } as i32;
    if fd < 0 && io::Error::last_os_error().raw_os_error() == Some(ENOSYS) {
        // SAFETY: a single component and O_NOFOLLOW prevent a symlink walk.
        fd = unsafe { openat(parent.as_raw_fd(), name.as_ptr(), how.flags as i32, mode) };
    }
    if fd < 0 {
        let error = io::Error::last_os_error();
        return Err(match error.raw_os_error() {
            Some(ELOOP | EXDEV) => Outcome::LinkOnPath,
            _ => error.into(),
        });
    }
    // SAFETY: a successful open above returns a new descriptor owned by this scope.
    let file = unsafe { File::from_raw_fd(fd) };
    let metadata = file.metadata()?;
    if metadata.is_symlink() || metadata.dev() != parent.metadata()?.dev() {
        return Err(Outcome::LinkOnPath);
    }
    if !(metadata.is_file() || metadata.is_dir()) {
        return Err(changed("special file"));
    }
    Ok(file)
}

// A name-based unlink or rename has no compare-inode option. Do not
// promote the operation if an unprivileged peer can rebind the name.
fn stable(file: &File) -> Result<()> {
    let meta = file.metadata()?;
    // SAFETY: geteuid reads process credentials and has no pointer arguments.
    if unsafe { geteuid() } == 0 && (meta.uid() != 0 || meta.mode() & 0o022 != 0) {
        return Err(Outcome::StillDenied);
    }
    Ok(())
}
pub(super) fn protect_replacement(parent: &File, file: &File) -> Result<()> {
    stable(parent)?;
    stable(file)
}
pub(super) fn open(parent: &File, name: &str, access: Access) -> Result<File> {
    let name = leaf(name)?;
    if matches!(access, Access::CreateFile | Access::CreateDirectory) {
        stable(parent)?;
        let directory = matches!(access, Access::CreateDirectory);
        let file = if directory {
            // SAFETY: live directory descriptor and a NUL-terminated single component.
            checked(unsafe { mkdirat(parent.as_raw_fd(), name.as_ptr(), 0o700) })?;
            relative(parent, &name, O_RDONLY | O_DIRECTORY, 0)
        } else {
            Ok(relative(parent, &name, O_WRONLY | O_CREAT | O_EXCL, 0o600)?)
        };
        let result = file.and_then(|file| {
            let meta = parent.metadata()?;
            // SAFETY: the freshly created handle is still owned and open.
            checked(unsafe { fchown(file.as_raw_fd(), meta.uid(), meta.gid()) })?;
            Ok(file)
        });
        if result.is_err() {
            // SAFETY: mkdirat or the exclusive open succeeded above.
            unsafe {
                unlinkat(
                    parent.as_raw_fd(),
                    name.as_ptr(),
                    if directory { AT_REMOVEDIR } else { 0 },
                )
            };
        }
        return result;
    }
    let file = relative(parent, &name, O_PATH, 0)?;
    if matches!(access, Access::Traverse) && !file.metadata()?.is_dir() {
        return Err(changed("parent"));
    }
    if matches!(access, Access::Read | Access::Change) {
        // Reopen only the pinned regular file or directory. Opening the user's
        // name a second time could open a substituted device or FIFO.
        return Ok(File::open(format!("/proc/self/fd/{}", file.as_raw_fd()))?);
    }
    Ok(file)
}
pub(super) fn identity(file: &File) -> Result<Fingerprint> {
    let m = file.metadata()?;
    Ok(Fingerprint {
        volume: m.dev(),
        id: [m.ino(), 0],
        directory: m.is_dir(),
        size: m.len(),
        modified: m
            .mtime()
            .checked_mul(1_000_000_000)
            .and_then(|v| v.checked_add(m.mtime_nsec()))
            .ok_or_else(|| changed("timestamp"))?,
        links: m.nlink(),
    })
}
fn confirm(parent: &File, name: &CStr, file: &File) -> Result<()> {
    stable(parent)?;
    check(&relative(parent, name, O_PATH, 0)?, &identity(file)?)
}
pub(super) fn remove(parent: &File, name: &str, file: &File, directory: bool) -> Result<()> {
    let name = leaf(name)?;
    confirm(parent, &name, file)?;
    // SAFETY: verified parent and leaf stay live. AT_REMOVEDIR never recurses.
    checked(unsafe {
        unlinkat(
            parent.as_raw_fd(),
            name.as_ptr(),
            if directory { AT_REMOVEDIR } else { 0 },
        )
    })
}
pub(super) fn rename(
    parent: &File,
    name: &str,
    file: &File,
    target: &Entry,
    replace: bool,
) -> Result<()> {
    let old = leaf(name)?;
    let new = leaf(&target.name)?;
    confirm(parent, &old, file)?;
    // SAFETY: both verified directory descriptors and leaf names stay live.
    checked(unsafe {
        syscall(
            SYS_renameat2,
            parent.as_raw_fd(),
            old.as_ptr(),
            target.parent.as_raw_fd(),
            new.as_ptr(),
            if replace { 0 } else { RENAME_NOREPLACE },
        )
    } as i32)
}
pub(super) fn attributes(file: &File, a: &Attributes) -> Result<()> {
    if a.read_only.is_some() || a.hidden.is_some() || a.archive.is_some() {
        return Err(changed("Windows attributes"));
    }
    if a.mtime.is_some() || a.atime.is_some() {
        let time = |v: Option<i64>| -> Result<timespec> {
            Ok(timespec {
                tv_sec: v
                    .unwrap_or_default()
                    .try_into()
                    .map_err(|_| changed("timestamp"))?,
                tv_nsec: if v.is_some() { 0 } else { UTIME_OMIT },
            })
        };
        let times = [time(a.atime)?, time(a.mtime)?];
        // SAFETY: times contains exactly the required two entries.
        checked(unsafe { futimens(file.as_raw_fd(), times.as_ptr()) })?;
    }
    if let Some(mode) = a.posix_mode {
        // SAFETY: mutation is on the checked open descriptor.
        checked(unsafe { fchmod(file.as_raw_fd(), mode) })?;
    }
    Ok(())
}
