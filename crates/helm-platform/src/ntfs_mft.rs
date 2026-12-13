//! Opt-in elevated Windows NTFS MFT/USN volume enumerator (ADR-0196).
//!
//! Disabled by default. Enable with `HELM_NTFS_MFT_SCAN=1` when running
//! elevated on Windows NTFS volumes. Unprivileged or non-NTFS calls return
//! `Err(PermissionDenied | Unsupported)` immediately without prompting for
//! elevation so callers fall back transparently to the parallel directory
//! walker.

use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Environment toggle that enables opt-in elevated NTFS MFT/USN scanning.
pub const OPT_IN_ENV: &str = "HELM_NTFS_MFT_SCAN";

/// Settings-driven opt-in (`performance.ntfs_mft_scan`, ADR-0197).
static SETTINGS_OPT_IN: AtomicBool = AtomicBool::new(false);

/// Update the in-process settings opt-in for elevated NTFS MFT volume scans.
pub fn set_settings_opt_in(enabled: bool) {
    SETTINGS_OPT_IN.store(enabled, Ordering::Relaxed);
}

/// One NTFS Master File Table entry yielded by `FSCTL_ENUM_USN_DATA`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NtfsMftEntry {
    /// 64-bit NTFS file reference number (48-bit MFT index + 16-bit sequence).
    pub file_ref: u64,
    /// Parent directory's 64-bit NTFS file reference number.
    pub parent_ref: u64,
    /// Native Windows file attribute flags (`FILE_ATTRIBUTE_*`).
    pub attributes: u32,
    /// Entry basename as stored in NTFS UTF-16.
    pub name: OsString,
}

impl NtfsMftEntry {
    /// Whether this MFT record represents a directory.
    pub const fn is_dir(&self) -> bool {
        const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
        self.attributes & FILE_ATTRIBUTE_DIRECTORY != 0
    }
}

/// Whether the user explicitly opted in via `performance.ntfs_mft_scan` or
/// [`OPT_IN_ENV`] (`1` / `true`).
pub fn is_opted_in() -> bool {
    if SETTINGS_OPT_IN.load(Ordering::Relaxed) {
        return true;
    }
    std::env::var(OPT_IN_ENV)
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
}

/// Enumerate every entry on the local NTFS volume containing `path` using
/// `DeviceIoControl(FSCTL_ENUM_USN_DATA)`.
///
/// Fails closed with `PermissionDenied` when the process lacks volume-read
/// privileges and `Unsupported` when not opted in, on non-Windows platforms,
/// or on non-NTFS volumes.
pub fn enumerate_volume_if_opted_in(path: &Path) -> io::Result<Vec<NtfsMftEntry>> {
    if !is_opted_in() {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!("NTFS MFT scan is opt-in (set {OPT_IN_ENV}=1 when elevated)"),
        ));
    }
    enumerate_volume(path)
}

/// Enumerate every entry on the local NTFS volume containing `path` regardless
/// of [`OPT_IN_ENV`] (callers should prefer [`enumerate_volume_if_opted_in`]).
#[cfg(windows)]
pub fn enumerate_volume(path: &Path) -> io::Result<Vec<NtfsMftEntry>> {
    use std::fs::OpenOptions;
    use std::mem::{offset_of, size_of};
    use std::os::windows::{ffi::OsStringExt, fs::OpenOptionsExt, io::AsRawHandle};
    use std::slice;

    use windows::Win32::Foundation::{ERROR_HANDLE_EOF, HANDLE, WIN32_ERROR};
    use windows::Win32::Storage::FileSystem::{
        FILE_READ_DATA, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    use windows::Win32::System::Ioctl::{
        FSCTL_ENUM_USN_DATA, FSCTL_GET_NTFS_VOLUME_DATA, MFT_ENUM_DATA_V0, NTFS_VOLUME_DATA_BUFFER,
        USN_RECORD_V2,
    };
    use windows::Win32::System::IO::DeviceIoControl;

    let drive_letter = extract_drive_letter(path).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "NTFS MFT scan requires a local drive-letter path",
        )
    })?;
    let volume_path = format!(r"\\.\{drive_letter}:");
    let volume = OpenOptions::new()
        .access_mode(FILE_READ_DATA.0)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0)
        .open(&volume_path)?;
    let handle = HANDLE(volume.as_raw_handle());

    // Verify this volume is actually NTFS before issuing USN enumeration.
    let mut vol_data = NTFS_VOLUME_DATA_BUFFER::default();
    let mut returned = 0u32;
    // SAFETY: `handle` is an open volume handle and `vol_data` is writable for its size.
    unsafe {
        DeviceIoControl(
            handle,
            FSCTL_GET_NTFS_VOLUME_DATA,
            None,
            0,
            Some((&mut vol_data as *mut NTFS_VOLUME_DATA_BUFFER).cast()),
            size_of::<NTFS_VOLUME_DATA_BUFFER>() as u32,
            Some(&mut returned),
            None,
        )
    }
    .map_err(|_| {
        io::Error::new(
            io::ErrorKind::Unsupported,
            format!("{volume_path} is not an accessible NTFS volume"),
        )
    })?;

    let mut med = MFT_ENUM_DATA_V0 {
        StartFileReferenceNumber: 0,
        LowUsn: 0,
        HighUsn: i64::MAX,
    };
    let mut buffer = vec![0u64; 64 * 1024 / 8]; // 64 KiB aligned buffer
    let mut entries = Vec::new();

    loop {
        let mut bytes_returned = 0u32;
        // SAFETY: `med` and `buffer` are valid, aligned, and exclusively borrowed.
        let status = unsafe {
            DeviceIoControl(
                handle,
                FSCTL_ENUM_USN_DATA,
                Some((&med as *const MFT_ENUM_DATA_V0).cast()),
                size_of::<MFT_ENUM_DATA_V0>() as u32,
                Some(buffer.as_mut_ptr().cast()),
                (buffer.len() * 8) as u32,
                Some(&mut bytes_returned),
                None,
            )
        };
        if let Err(err) = status {
            if WIN32_ERROR::from_error(&err) == Some(ERROR_HANDLE_EOF) {
                break;
            }
            return Err(io::Error::from(err));
        }
        let total_bytes = bytes_returned as usize;
        if total_bytes <= 8 {
            break;
        }
        // First 8 bytes hold the next `StartFileReferenceNumber` cursor.
        med.StartFileReferenceNumber = buffer[0];
        let raw_bytes: &[u8] =
            // SAFETY: `buffer` is initialized for `total_bytes <= buffer.len() * 8`.
            unsafe { slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), total_bytes) };
        let mut offset = 8usize;
        while offset + size_of::<USN_RECORD_V2>() <= total_bytes {
            // SAFETY: `USN_RECORD_V2` records are 8-byte aligned within `buffer`
            // and bounds-checked against `total_bytes`.
            let record = unsafe { &*(raw_bytes.as_ptr().add(offset).cast::<USN_RECORD_V2>()) };
            let rec_len = record.RecordLength as usize;
            if rec_len < size_of::<USN_RECORD_V2>() || offset + rec_len > total_bytes {
                break;
            }
            if record.MajorVersion == 2 {
                let name_offset = record.FileNameOffset as usize;
                let name_len = record.FileNameLength as usize;
                let min_offset = offset_of!(USN_RECORD_V2, FileName);
                if name_offset >= min_offset
                    && name_len > 0
                    && name_len.is_multiple_of(2)
                    && name_offset + name_len <= rec_len
                {
                    let name_ptr =
                        // SAFETY: range verified inside `raw_bytes[offset..offset + rec_len]`.
                        unsafe { raw_bytes.as_ptr().add(offset + name_offset).cast::<u16>() };
                    let wide = unsafe { slice::from_raw_parts(name_ptr, name_len / 2) };
                    entries.push(NtfsMftEntry {
                        file_ref: record.FileReferenceNumber,
                        parent_ref: record.ParentFileReferenceNumber,
                        attributes: record.FileAttributes,
                        name: OsString::from_wide(wide),
                    });
                }
            }
            offset += rec_len;
        }
    }

    Ok(entries)
}

#[cfg(not(windows))]
pub fn enumerate_volume(_path: &Path) -> io::Result<Vec<NtfsMftEntry>> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "NTFS MFT scan is only supported on Windows",
    ))
}

#[cfg(windows)]
fn extract_drive_letter(path: &Path) -> Option<char> {
    use std::path::{Component, Prefix};
    match path.components().next()? {
        Component::Prefix(prefix) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => Some(letter as char),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_by_default_fails_closed_with_unsupported() {
        // Without setting HELM_NTFS_MFT_SCAN, opt-in guard returns Unsupported
        // unless the host explicitly opted in.
        if !is_opted_in() {
            let err = enumerate_volume_if_opted_in(Path::new(".")).unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::Unsupported);
        }
    }

    #[cfg(windows)]
    #[test]
    fn extract_drive_letter_handles_standard_and_verbatim_paths() {
        assert_eq!(extract_drive_letter(Path::new(r"S:\archive")), Some('S'));
        assert_eq!(
            extract_drive_letter(Path::new(r"\\?\C:\Windows")),
            Some('C')
        );
        assert_eq!(extract_drive_letter(Path::new(r"\\server\share\a")), None);
        assert_eq!(extract_drive_letter(Path::new("relative/path")), None);
    }

    #[cfg(windows)]
    #[test]
    fn unprivileged_volume_probe_returns_clean_io_error_without_panic() {
        // Either succeeds (when running elevated) or fails cleanly with
        // PermissionDenied / Unsupported — never panics.
        let result = enumerate_volume(Path::new(r"C:\"));
        if let Err(err) = result {
            assert!(
                matches!(
                    err.kind(),
                    io::ErrorKind::PermissionDenied | io::ErrorKind::Unsupported
                ),
                "unexpected error kind: {err:?}"
            );
        }
    }
}
