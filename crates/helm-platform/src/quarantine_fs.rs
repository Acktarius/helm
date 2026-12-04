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
