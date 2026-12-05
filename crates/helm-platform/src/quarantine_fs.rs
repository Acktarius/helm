//! Filesystem mutations confined to an identified quarantine directory.

use std::io;
use std::path::Path;

use crate::folder_identity::FolderIdentity;

#[cfg(all(
    test,
    any(
        windows,
        all(target_os = "linux", target_env = "gnu"),
        target_os = "macos"
    )
))]
#[path = "quarantine_fs_tests.rs"]
mod tests;

#[cfg(windows)]
#[path = "quarantine_fs_windows.rs"]
mod native;
#[cfg(any(all(target_os = "linux", target_env = "gnu"), target_os = "macos"))]
#[path = "quarantine_fs_unix.rs"]
mod native;

/// Remove a completed receipt only while it still has the reviewed contents.
pub fn remove_receipt(path: &Path, parent: &FolderIdentity, contents: &[u8]) -> io::Result<()> {
    #[cfg(any(
        windows,
        all(target_os = "linux", target_env = "gnu"),
        target_os = "macos"
    ))]
    return native::remove_receipt(path, parent, contents);
    #[cfg(not(any(
        windows,
        all(target_os = "linux", target_env = "gnu"),
        target_os = "macos"
    )))]
    {
        let _ = (path, parent, contents);
        Err(io::ErrorKind::Unsupported.into())
    }
}

/// Publish a reviewed pending receipt under its final sibling name without replacement.
pub fn finish_receipt(
    pending: &Path,
    destination: &Path,
    parent: &FolderIdentity,
    contents: &[u8],
) -> io::Result<()> {
    let name = sibling_name(pending, destination)?;
    #[cfg(any(
        windows,
        all(target_os = "linux", target_env = "gnu"),
        target_os = "macos"
    ))]
    return native::finish_receipt(pending, name, parent, contents);
    #[cfg(not(any(
        windows,
        all(target_os = "linux", target_env = "gnu"),
        target_os = "macos"
    )))]
    {
        let _ = (name, parent, contents);
        Err(io::ErrorKind::Unsupported.into())
    }
}

/// Return an interrupted Unix apply's private staging folder to its original sibling name.
pub fn return_staged_folder(
    staging: &Path,
    original: &Path,
    parent: &FolderIdentity,
    folder: &FolderIdentity,
) -> io::Result<()> {
    let name = sibling_name(staging, original)?;
    #[cfg(any(all(target_os = "linux", target_env = "gnu"), target_os = "macos"))]
    return native::return_staged_folder(staging, name, parent, folder);
    #[cfg(not(any(all(target_os = "linux", target_env = "gnu"), target_os = "macos")))]
    {
        let _ = (name, parent, folder);
        Err(io::ErrorKind::Unsupported.into())
    }
}

fn sibling_name<'a>(source: &Path, target: &'a Path) -> io::Result<&'a std::ffi::OsStr> {
    if source.parent() != target.parent() || source == target {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    target
        .file_name()
        .ok_or_else(|| io::ErrorKind::InvalidInput.into())
}

/// Permanently remove a staged quarantine tree without traversing links or mounts.
///
/// The byte count describes regular files actually unlinked, including when a
/// later error stops removal. The remaining tree and receipt stay recoverable.
pub fn remove_tree(
    path: &Path,
    parent: &FolderIdentity,
    folder: &FolderIdentity,
    entries: usize,
    removed_bytes: &mut u64,
) -> io::Result<()> {
    #[cfg(any(
        windows,
        all(target_os = "linux", target_env = "gnu"),
        target_os = "macos"
    ))]
    return native::remove_tree(path, parent, folder, entries, removed_bytes);
    #[cfg(not(any(
        windows,
        all(target_os = "linux", target_env = "gnu"),
        target_os = "macos"
    )))]
    {
        let _ = (path, parent, folder, entries, removed_bytes);
        Err(io::ErrorKind::Unsupported.into())
    }
}
