//! Atomic same-filesystem rename that refuses an occupied destination.

use std::io;
use std::path::Path;

/// Whether this build has a native no-replace rename primitive.
pub const fn supported() -> bool {
    cfg!(any(target_os = "linux", target_os = "macos", windows))
}

/// Atomically move `source` to a vacant `destination` without replacement.
///
/// An occupied destination returns [`io::ErrorKind::AlreadyExists`] and both
/// entries stay unchanged. The operation is limited to one filesystem, like
/// an ordinary rename.
pub fn rename(source: &Path, destination: &Path) -> io::Result<()> {
    platform_rename(source, destination)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn c_path(path: &Path) -> io::Result<std::ffi::CString> {
    use std::os::unix::ffi::OsStrExt;

    std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "filesystem path contains an interior NUL byte",
        )
    })
}

#[cfg(target_os = "linux")]
fn platform_rename(source: &Path, destination: &Path) -> io::Result<()> {
    let source = c_path(source)?;
    let destination = c_path(destination)?;
    // Direct syscall: rustc's bundled musl (used for static helm-tui) does
    // not export a `renameat2` libc symbol even though the `libc` crate
    // declares one. `SYS_renameat2` is the kernel interface on every Linux.
    // SAFETY: both pointers come from live `CString`s and remain valid for
    // the call. `AT_FDCWD` makes both paths relative to the current process,
    // exactly as `std::fs::rename` would resolve relative inputs.
    let result = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            libc::AT_FDCWD as libc::c_long,
            source.as_ptr() as libc::c_long,
            libc::AT_FDCWD as libc::c_long,
            destination.as_ptr() as libc::c_long,
            libc::RENAME_NOREPLACE as libc::c_long,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(target_os = "macos")]
fn platform_rename(source: &Path, destination: &Path) -> io::Result<()> {
    let source = c_path(source)?;
    let destination = c_path(destination)?;
    // SAFETY: both pointers come from live `CString`s and remain valid for
    // the call. `RENAME_EXCL` asks the kernel to refuse replacement.
    let result =
        unsafe { libc::renamex_np(source.as_ptr(), destination.as_ptr(), libc::RENAME_EXCL) };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(windows)]
fn platform_rename(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileW(existing: *const u16, destination: *const u16) -> i32;
    }

    let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    // SAFETY: both inputs are live NUL-terminated UTF-16 buffers. `MoveFileW`
    // has no replace flag and fails when `destination` already exists.
    let result = unsafe { MoveFileW(source.as_ptr(), destination.as_ptr()) };
    if result != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn platform_rename(_source: &Path, _destination: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "atomic rename without replacement is unsupported on this platform",
    ))
}
