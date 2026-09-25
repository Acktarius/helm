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
/// entries stay unchanged. A filesystem that offers no way to refuse
/// replacement atomically — a macOS volume that rejects `RENAME_EXCL`, a
/// Linux filesystem with neither `RENAME_NOREPLACE` nor hard links — returns
/// [`io::ErrorKind::Unsupported`], again with both entries unchanged, so a
/// caller can tell "cannot be done here" from a failure. The operation is
/// limited to one filesystem, like an ordinary rename.
pub fn rename(source: &Path, destination: &Path) -> io::Result<()> {
    platform_rename(source, destination)
}

/// The filesystem has no primitive that refuses replacement atomically.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn no_primitive(error: io::Error) -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        format!("this filesystem cannot rename without replacement atomically: {error}"),
    )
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
        return Ok(());
    }
    let error = io::Error::last_os_error();
    match error.raw_os_error() {
        // The kernel predates `renameat2` (ENOSYS) or the filesystem does not
        // implement `RENAME_NOREPLACE` (EINVAL — e.g. some network and FUSE
        // filesystems). A hard link is the other atomic "create only if
        // vacant" a POSIX filesystem offers, so publish through it — for
        // non-directories only: a directory cannot be hard-linked, and an
        // EINVAL on a directory rename means something else entirely (moving
        // it beneath itself), which must be reported as the kernel said.
        Some(libc::EINVAL | libc::ENOSYS) if !is_directory(&source) => {
            link_then_unlink(&source, &destination)
        }
        _ => Err(error),
    }
}

#[cfg(target_os = "linux")]
fn is_directory(path: &std::ffi::CStr) -> bool {
    use std::os::unix::ffi::OsStrExt;

    std::fs::symlink_metadata(std::ffi::OsStr::from_bytes(path.to_bytes()))
        .is_ok_and(|meta| meta.is_dir())
}

/// No-replace move through `link(2)` + `unlink(2)`.
///
/// `link` fails with `EEXIST` when `destination` is occupied, so the vacancy
/// check and the publication are one step, exactly as with
/// `RENAME_NOREPLACE`. If the old name then cannot be removed, the new link is
/// withdrawn again so the call either moved the entry or changed nothing.
#[cfg(target_os = "linux")]
fn link_then_unlink(source: &std::ffi::CStr, destination: &std::ffi::CStr) -> io::Result<()> {
    // SAFETY: both pointers come from live NUL-terminated strings that
    // outlive each call.
    if unsafe { libc::link(source.as_ptr(), destination.as_ptr()) } != 0 {
        let error = io::Error::last_os_error();
        return Err(match error.raw_os_error() {
            // No hard links here either (FAT and similar answer `EPERM` for a
            // regular file; some FUSE and network mounts `EOPNOTSUPP`/
            // `ENOSYS`): no primitive is left that refuses replacement.
            Some(libc::EPERM | libc::EOPNOTSUPP | libc::ENOSYS) => no_primitive(error),
            _ => error,
        });
    }
    // SAFETY: as above.
    if unsafe { libc::unlink(source.as_ptr()) } != 0 {
        let error = io::Error::last_os_error();
        // SAFETY: as above. Best effort: the link we just made is ours.
        unsafe { libc::unlink(destination.as_ptr()) };
        return Err(error);
    }
    Ok(())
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
        return Ok(());
    }
    let error = io::Error::last_os_error();
    match error.raw_os_error() {
        // The volume does not implement `RENAME_EXCL` (some network
        // filesystems).
        Some(libc::ENOTSUP | libc::EOPNOTSUPP) => Err(no_primitive(error)),
        _ => Err(error),
    }
}

#[cfg(windows)]
fn platform_rename(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(existing: *const u16, destination: *const u16, flags: u32) -> i32;
    }

    let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    // SAFETY: both inputs are live NUL-terminated UTF-16 buffers.
    //
    // Flags `0`: no `MOVEFILE_REPLACE_EXISTING`, so an occupied destination
    // fails with `ERROR_ALREADY_EXISTS`/`ERROR_FILE_EXISTS` (both
    // `ErrorKind::AlreadyExists`); and no `MOVEFILE_COPY_ALLOWED`, so a move
    // that would cross volumes fails instead of degrading into a
    // non-atomic copy-then-delete. `\\?\` paths are passed through as-is.
    let result = unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0) };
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
