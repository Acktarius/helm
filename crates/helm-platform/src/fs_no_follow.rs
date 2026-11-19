//! Final-component probes and regular-file opens that never resolve a link.

use std::fs::{self, File, Metadata};
use std::io;
use std::path::Path;

/// A rename-stable identity for one explicitly observed Windows node.
/// Attribute access and no-follow flags keep this usable for files, folders
/// and links without reading contents. Listing enumeration does not call it.
#[cfg(windows)]
pub fn entry_identity(path: &Path) -> io::Result<[u64; 4]> {
    use std::os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    };
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        FileIdInfo, GetFileInformationByHandleEx, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_INFO, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    let file = fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .share_mode(FILE_SHARE_DELETE.0 | FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)?;
    let mut info = FILE_ID_INFO::default();
    // SAFETY: file owns a live handle; the output buffer matches FileIdInfo.
    unsafe {
        GetFileInformationByHandleEx(
            HANDLE(file.as_raw_handle()),
            FileIdInfo,
            std::ptr::from_mut(&mut info).cast(),
            std::mem::size_of::<FILE_ID_INFO>() as u32,
        )
    }
    .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xffff))?;
    let birth = file.metadata()?.creation_time();
    if birth == 0 || info.FileId.Identifier.iter().all(|byte| *byte == 0) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "native entry identity is unavailable",
        ));
    }
    let mut low = [0; 8];
    low.copy_from_slice(&info.FileId.Identifier[..8]);
    let mut high = [0; 8];
    high.copy_from_slice(&info.FileId.Identifier[8..]);
    Ok([
        info.VolumeSerialNumber,
        u64::from_le_bytes(low),
        u64::from_le_bytes(high),
        birth,
    ])
}

/// Why a no-follow regular-file open was refused.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("link refused")]
    Link,
    #[error("is a directory")]
    Directory,
    #[error("not a regular file")]
    SpecialFile,
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Metadata of the final node and whether it is a link-type node.
/// No following target-kind lookup is performed, including for reparse points.
pub fn metadata(path: &Path) -> io::Result<(Metadata, bool)> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::FILE_READ_ATTRIBUTES;

        let file = windows_options()
            .access_mode(FILE_READ_ATTRIBUTES.0)
            .open(path)?;
        let link = windows_link(&file)?;
        Ok((file.metadata()?, link))
    }
    #[cfg(not(windows))]
    {
        let metadata = fs::symlink_metadata(path)?;
        let link = metadata.file_type().is_symlink();
        Ok((metadata, link))
    }
}

/// Open and validate the same handle before any content is read.
pub fn open_regular_file(path: &Path) -> Result<File, OpenError> {
    #[cfg(unix)]
    let opened = {
        use std::os::unix::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
    };
    #[cfg(windows)]
    let opened = windows_options().open(path);
    #[cfg(not(any(unix, windows)))]
    let opened: io::Result<File> = Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "no-follow regular-file open is unavailable",
    ));

    let file = opened.map_err(|error| {
        #[cfg(unix)]
        {
            if error.raw_os_error() == Some(libc::ELOOP) {
                return OpenError::Link;
            }
            // Sockets can fail at open, before there is a handle to classify.
            // lstat on this error path never follows a target.
            if let Ok(metadata) = fs::symlink_metadata(path) {
                if !metadata.file_type().is_symlink() && !metadata.is_dir() && !metadata.is_file() {
                    return OpenError::SpecialFile;
                }
            }
        }
        OpenError::Io(error)
    })?;
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::Storage::FileSystem::{GetFileType, FILE_TYPE_DISK};

        // SAFETY: the borrowed handle stays open throughout the OS call.
        if unsafe { GetFileType(HANDLE(file.as_raw_handle())) } != FILE_TYPE_DISK {
            return Err(OpenError::SpecialFile);
        }
        if windows_link(&file)? {
            return Err(OpenError::Link);
        }
    }
    let metadata = file.metadata()?;
    if metadata.is_dir() {
        return Err(OpenError::Directory);
    }
    if !metadata.is_file() {
        return Err(OpenError::SpecialFile);
    }
    Ok(file)
}

#[cfg(windows)]
fn windows_options() -> fs::OpenOptions {
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    };

    let mut options = fs::OpenOptions::new();
    options
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0 | FILE_FLAG_BACKUP_SEMANTICS.0);
    options
}

#[cfg(windows)]
fn windows_link(file: &File) -> io::Result<bool> {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::{
        FileAttributeTagInfo, GetFileInformationByHandleEx, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_ATTRIBUTE_TAG_INFO,
    };

    let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
    // SAFETY: the output buffer has the requested size, and file owns a live handle.
    unsafe {
        GetFileInformationByHandleEx(
            HANDLE(file.as_raw_handle()),
            FileAttributeTagInfo,
            std::ptr::from_mut(&mut info).cast(),
            std::mem::size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32,
        )
    }
    .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xffff))?;
    // IsReparseTagNameSurrogate: storage placeholders lack this bit and remain
    // ordinary files/directories. Symlinks, junctions and other redirectors have it.
    Ok(info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
        && info.ReparseTag & 0x2000_0000 != 0)
}

#[cfg(all(test, windows))]
mod identity_tests {
    #[test]
    fn phase4_native_identity_survives_rename_and_rejects_replacement() {
        let dir = tempfile::tempdir().expect("owned fixture");
        let first = dir.path().join("first");
        let second = dir.path().join("second");
        std::fs::create_dir(&first).expect("mkdir");
        let identity = super::entry_identity(&first).expect("identity");
        std::fs::rename(&first, &second).expect("rename");
        assert_eq!(
            super::entry_identity(&second).expect("renamed identity"),
            identity
        );
        std::fs::create_dir(&first).expect("replacement");
        assert_ne!(
            super::entry_identity(&first).expect("replacement identity"),
            identity
        );
    }
}
