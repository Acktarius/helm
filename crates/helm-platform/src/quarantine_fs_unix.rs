use std::ffi::{CStr, CString, OsStr};
use std::fs::File;
use std::io::{self, Read as _};
use std::os::fd::{AsRawFd as _, FromRawFd as _, IntoRawFd as _};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Component, Path};
use std::ptr::NonNull;

use crate::folder_identity::{
    capture_open_directory, FolderIdentity, IdentityCancelToken, IdentityCapture,
};

pub(super) fn remove_receipt(
    path: &Path,
    parent: &FolderIdentity,
    contents: &[u8],
) -> io::Result<()> {
    let (parent, name) = open_parent(path, parent)?;
    let receipt = open_at(&parent, &name, false)?;
    if !receipt.metadata()?.is_file() || mount(&receipt)? != mount(&parent)? {
        return Err(io::Error::other(
            "The receipt is not a plain file on this mount.",
        ));
    }
    let mut actual = Vec::new();
    (&receipt)
        .take((contents.len() + 1) as u64)
        .read_to_end(&mut actual)?;
    if contents != actual {
        return Err(io::Error::other(
            "The receipt changed during the operation.",
        ));
    }
    verify_entry(&parent, &name, &receipt.metadata()?, mount(&parent)?)?;
    unlink(&parent, &name, false)
}

pub(super) fn remove_tree(
    path: &Path,
    parent: &FolderIdentity,
    folder: &FolderIdentity,
    mut entries: usize,
    removed_bytes: &mut u64,
) -> io::Result<()> {
    let (parent, name) = open_parent(path, parent)?;
    let mount = mount(&parent)?;
    let root = open_at(&parent, &name, true)?;
    verify_identity(&root, folder)?;
    let root_metadata = root.metadata()?;
    verify_entry(&parent, &name, &root_metadata, mount)?;
    let mut stack = vec![Frame::open(root, name)?];
    while let Some(root) = stack.first() {
        verify_entry(&parent, &root.name, &root_metadata, mount)?;
        let frame = stack.last_mut().ok_or(io::ErrorKind::InvalidData)?;
        if let Some(name) = frame.children.next_name()? {
            entries = entries.checked_sub(1).ok_or_else(|| {
                io::Error::other("The folder exceeded the quarantine entry limit during purge.")
            })?;
            let before = inspect(&frame.directory, &name, mount)?;
            if before.st_mode & libc::S_IFMT == libc::S_IFDIR {
                let directory = open_at(&frame.directory, &name, true)?;
                verify_entry(&frame.directory, &name, &directory.metadata()?, mount)?;
                if directory.metadata()?.ino() != before.st_ino {
                    return Err(io::Error::other(
                        "A directory changed identity during purge.",
                    ));
                }
                stack.push(Frame::open(directory, name)?);
            } else if before.st_mode & libc::S_IFMT == libc::S_IFREG {
                // This only unlinks a single child under the open directory.
                // Even a concurrent symlink replacement cannot redirect it.
                let verified = inspect(&frame.directory, &name, mount)?;
                if before.st_ino != verified.st_ino || before.st_mode != verified.st_mode {
                    return Err(io::Error::other("An entry changed identity during purge."));
                }
                unlink(&frame.directory, &name, false)?;
                *removed_bytes =
                    removed_bytes.saturating_add(u64::try_from(verified.st_size).unwrap_or(0));
            } else {
                return Err(io::Error::other(
                    "A link or special file appeared during purge.",
                ));
            }
        } else if let Some(frame) = stack.pop() {
            let containing = stack.last().map_or(&parent, |entry| &entry.directory);
            verify_entry(containing, &frame.name, &frame.directory.metadata()?, mount)?;
            unlink(containing, &frame.name, true)?;
        }
    }
    Ok(())
}

fn open_parent(path: &Path, expected: &FolderIdentity) -> io::Result<(File, CString)> {
    let path_parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let name = component(path.file_name().ok_or(io::ErrorKind::InvalidInput)?)?;
    if !path_parent.is_absolute() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut directory = File::open("/")?;
    for part in path_parent.components() {
        match part {
            Component::RootDir => {}
            Component::Normal(part) => directory = open_at(&directory, &component(part)?, true)?,
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        }
    }
    verify_identity(&directory, expected)?;
    Ok((directory, name))
}

fn component(value: &OsStr) -> io::Result<CString> {
    CString::new(value.as_bytes()).map_err(|_| io::ErrorKind::InvalidInput.into())
}

fn open_at(parent: &File, name: &CStr, directory: bool) -> io::Result<File> {
    let flags = libc::O_RDONLY
        | libc::O_NOFOLLOW
        | libc::O_CLOEXEC
        | if directory {
            libc::O_DIRECTORY
        } else {
            libc::O_NONBLOCK
        };
    // SAFETY: parent is an open directory, and name has one terminating NUL.
    let fd = unsafe { libc::openat(parent.as_raw_fd(), name.as_ptr(), flags) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a successful openat returns a uniquely owned descriptor.
    Ok(unsafe { File::from_raw_fd(fd) })
}

fn verify_identity(directory: &File, expected: &FolderIdentity) -> io::Result<()> {
    let identity = capture_open_directory(directory, &IdentityCancelToken::default())
        .map_err(io::Error::other)?;
    if identity == IdentityCapture::Captured(expected.clone()) {
        Ok(())
    } else {
        Err(io::Error::other(
            "The quarantine directory changed identity.",
        ))
    }
}

fn inspect(parent: &File, name: &CStr, expected_mount: u64) -> io::Result<libc::stat> {
    // SAFETY: stat is an initialized output buffer with the expected layout.
    let mut info: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: the live descriptor anchors the single component lookup.
    if unsafe {
        libc::fstatat(
            parent.as_raw_fd(),
            name.as_ptr(),
            &mut info,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    #[cfg(target_os = "linux")]
    let actual_mount = mount_at(parent, name, libc::AT_SYMLINK_NOFOLLOW)?;
    #[cfg(target_os = "macos")]
    let actual_mount = info.st_dev as u64;
    if actual_mount != expected_mount {
        return Err(io::Error::other("A mount boundary appeared during purge."));
    }
    Ok(info)
}

fn verify_entry(
    parent: &File,
    name: &CStr,
    expected: &std::fs::Metadata,
    mount: u64,
) -> io::Result<()> {
    let found = inspect(parent, name, mount)?;
    let kind = if expected.is_dir() {
        libc::S_IFDIR
    } else {
        libc::S_IFREG
    };
    if found.st_ino != expected.ino() || found.st_mode & libc::S_IFMT != kind {
        return Err(io::Error::other(
            "An entry changed identity during quarantine cleanup.",
        ));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn mount(file: &File) -> io::Result<u64> {
    mount_at(file, c"", libc::AT_EMPTY_PATH)
}

#[cfg(target_os = "linux")]
fn mount_at(file: &File, name: &CStr, flags: i32) -> io::Result<u64> {
    // SAFETY: statx is initialized and matches the kernel output layout.
    let mut info: libc::statx = unsafe { std::mem::zeroed() };
    // SAFETY: the descriptor and terminating name stay live for the call.
    if unsafe {
        libc::statx(
            file.as_raw_fd(),
            name.as_ptr(),
            flags,
            libc::STATX_MNT_ID,
            &mut info,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    if info.stx_mask & libc::STATX_MNT_ID == 0 || info.stx_mnt_id == 0 {
        return Err(io::ErrorKind::Unsupported.into());
    }
    Ok(info.stx_mnt_id)
}

#[cfg(target_os = "macos")]
fn mount(file: &File) -> io::Result<u64> {
    Ok(file.metadata()?.dev())
}

fn unlink(parent: &File, name: &CStr, directory: bool) -> io::Result<()> {
    let flags = if directory { libc::AT_REMOVEDIR } else { 0 };
    // SAFETY: this operates on just the named child without following a link.
    if unsafe { libc::unlinkat(parent.as_raw_fd(), name.as_ptr(), flags) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

struct Frame {
    directory: File,
    name: CString,
    children: DirectoryEntries,
}

impl Frame {
    fn open(directory: File, name: CString) -> io::Result<Self> {
        let children = DirectoryEntries::open(&directory)?;
        Ok(Self {
            directory,
            name,
            children,
        })
    }
}

struct DirectoryEntries(NonNull<libc::DIR>);

impl DirectoryEntries {
    fn open(directory: &File) -> io::Result<Self> {
        let cloned = directory.try_clone()?;
        // SAFETY: on success fdopendir takes ownership of the cloned descriptor.
        let directory = unsafe { libc::fdopendir(cloned.as_raw_fd()) };
        let directory = NonNull::new(directory).ok_or_else(io::Error::last_os_error)?;
        let _owned_by_stream = cloned.into_raw_fd();
        Ok(Self(directory))
    }

    fn next_name(&mut self) -> io::Result<Option<CString>> {
        loop {
            // SAFETY: readdir accesses our live stream exclusively; the next
            // call invalidates this result, so the component is copied first.
            unsafe {
                let errno = dir_errno();
                *errno = 0;
                let entry = libc::readdir(self.0.as_ptr());
                if entry.is_null() {
                    return match *errno {
                        0 => Ok(None),
                        error => Err(io::Error::from_raw_os_error(error)),
                    };
                }
                let name = CStr::from_ptr((*entry).d_name.as_ptr());
                if name != c"." && name != c".." {
                    return Ok(Some(name.to_owned()));
                }
            }
        }
    }
}

impl Drop for DirectoryEntries {
    fn drop(&mut self) {
        // SAFETY: each successful fdopendir is closed by its sole owner.
        let _ = unsafe { libc::closedir(self.0.as_ptr()) };
    }
}

#[cfg(target_os = "linux")]
fn dir_errno() -> *mut libc::c_int {
    // SAFETY: libc returns the calling thread's errno location.
    unsafe { libc::__errno_location() }
}

#[cfg(target_os = "macos")]
fn dir_errno() -> *mut libc::c_int {
    // SAFETY: libc returns the calling thread's errno location.
    unsafe { libc::__error() }
}
