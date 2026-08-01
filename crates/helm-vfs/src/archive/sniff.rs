//! Extension allowlist + magic-byte archive kind sniffer.

use crate::error::{Result, VfsError};
use crate::provider::VfsProvider;
use crate::vpath::VPath;

/// Confirmed archive format after extension allowlist + magic check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArchiveKind {
    /// ZIP container (`.zip`).
    Zip,
    /// Uncompressed tar (`.tar`).
    Tar,
    /// Gzip-compressed tar as a single kind (`.tar.gz` / `.tgz`).
    TarGz,
}

/// Returns `true` when `name`'s extension is in the archive enter allowlist.
pub fn is_archive_extension(name: &str) -> bool {
    candidate_kind(name).is_some()
}

/// Map an allowlisted path to an [`ArchiveKind`] after confirming magic bytes.
///
/// Extension selects the candidate kind; magic on the file contents confirms
/// it. Wrong magic or a non-allowlisted extension yields
/// [`VfsError::InvalidInput`] — never a panic.
pub fn sniff_archive(provider: &dyn VfsProvider, path: &VPath) -> Result<ArchiveKind> {
    let file_name = path
        .segments()
        .last()
        .map(crate::name::VfsName::display)
        .unwrap_or_default();

    let Some(kind) = candidate_kind(&file_name) else {
        return Err(VfsError::InvalidInput {
            message: format!(
                "path {} is not an allowlisted archive extension",
                path.display()
            ),
        });
    };

    let mut handle = provider.read(path)?;
    let header = read_prefix(&mut handle, magic_read_len(kind))?;
    if !magic_matches(kind, &header) {
        return Err(VfsError::InvalidInput {
            message: format!(
                "path {} extension suggests {:?} but magic bytes do not match",
                path.display(),
                kind
            ),
        });
    }
    Ok(kind)
}

/// Candidate kind from the allowlist only (compound `.tar.gz` before `.tar`).
fn candidate_kind(name: &str) -> Option<ArchiveKind> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        Some(ArchiveKind::TarGz)
    } else if lower.ends_with(".tar") {
        Some(ArchiveKind::Tar)
    } else if lower.ends_with(".zip") {
        Some(ArchiveKind::Zip)
    } else {
        None
    }
}

fn magic_read_len(kind: ArchiveKind) -> usize {
    match kind {
        // Local-file header / EOCD signature is 4 bytes at offset 0.
        ArchiveKind::Zip => 4,
        // Gzip ID1/ID2.
        ArchiveKind::TarGz => 2,
        // ustar magic lives at offset 257 (`ustar\0` or `ustar `).
        ArchiveKind::Tar => 262,
    }
}

fn read_prefix(handle: &mut crate::provider::ReadHandle, want: usize) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(want);
    let mut buf = [0u8; 512];
    while out.len() < want {
        let n = handle.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let take = n.min(want - out.len());
        out.extend_from_slice(&buf[..take]);
    }
    Ok(out)
}

fn magic_matches(kind: ArchiveKind, header: &[u8]) -> bool {
    match kind {
        ArchiveKind::Zip => is_zip_magic(header),
        ArchiveKind::TarGz => header.len() >= 2 && header[0] == 0x1f && header[1] == 0x8b,
        ArchiveKind::Tar => is_ustar_magic(header),
    }
}

fn is_zip_magic(header: &[u8]) -> bool {
    if header.len() < 4 {
        return false;
    }
    // Local file header `PK\x03\x04` or empty-archive EOCD `PK\x05\x06`.
    matches!(&header[..4], b"PK\x03\x04" | b"PK\x05\x06")
}

fn is_ustar_magic(header: &[u8]) -> bool {
    if header.len() < 262 {
        return false;
    }
    // POSIX `ustar\0` or old GNU `ustar `.
    &header[257..262] == b"ustar"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{Capabilities, ReadHandle, ReadSource};
    use std::collections::HashMap;
    use std::io::Write;

    fn vp(s: &str) -> VPath {
        VPath::parse(s).expect("valid test path")
    }

    /// Minimal in-memory provider — unit tests cannot use `FakeVfs` (testkit
    /// depends on this crate; path-dep duplication breaks the trait object).
    struct BytesProvider {
        files: HashMap<String, Vec<u8>>,
    }

    impl BytesProvider {
        fn with_file(path: &str, bytes: Vec<u8>) -> Self {
            let mut files = HashMap::new();
            files.insert(path.to_owned(), bytes);
            Self { files }
        }
    }

    struct SliceSource {
        bytes: Vec<u8>,
        pos: usize,
    }

    impl ReadSource for SliceSource {
        fn read_chunk(&mut self, buf: &mut [u8]) -> Result<usize> {
            let remain = self.bytes.len().saturating_sub(self.pos);
            let n = remain.min(buf.len());
            buf[..n].copy_from_slice(&self.bytes[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }
    }

    impl VfsProvider for BytesProvider {
        fn capabilities(&self) -> Capabilities {
            Capabilities {
                read: true,
                ..Capabilities::default()
            }
        }

        fn read(&self, path: &VPath) -> Result<ReadHandle> {
            let key = path.display();
            match self.files.get(&key) {
                Some(bytes) => Ok(ReadHandle::new(Box::new(SliceSource {
                    bytes: bytes.clone(),
                    pos: 0,
                }))),
                None => Err(VfsError::NotFound { path: key }),
            }
        }
    }

    /// Minimal empty ZIP: end-of-central-directory record only (`PK\x05\x06`).
    fn empty_zip_bytes() -> Vec<u8> {
        vec![
            0x50, 0x4b, 0x05, 0x06, // EOCD signature
            0x00, 0x00, 0x00, 0x00, // disks
            0x00, 0x00, 0x00, 0x00, // entry counts
            0x00, 0x00, 0x00, 0x00, // CD size
            0x00, 0x00, 0x00, 0x00, // CD offset
            0x00, 0x00, // comment len
        ]
    }

    /// ZIP local-file header magic (`PK\x03\x04`) plus padding.
    fn zip_local_header_prefix() -> Vec<u8> {
        let mut bytes = vec![0x50, 0x4b, 0x03, 0x04];
        bytes.extend_from_slice(&[0u8; 26]);
        bytes
    }

    /// Build a gzip-compressed ustar stream containing one member.
    fn tar_gz_bytes() -> Vec<u8> {
        let mut tar_buf = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut tar_buf);
            let mut header = tar::Header::new_gnu();
            header.set_path("hello.txt").expect("path");
            header.set_size(5);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append(&header, b"hello".as_slice())
                .expect("append");
            builder.finish().expect("finish tar");
        }
        let mut out = Vec::new();
        {
            let mut encoder =
                flate2::write::GzEncoder::new(&mut out, flate2::Compression::default());
            encoder.write_all(&tar_buf).expect("gzip write");
            encoder.finish().expect("gzip finish");
        }
        out
    }

    /// Uncompressed ustar with one member — fixture for plain `.tar` magic.
    fn plain_tar_bytes() -> Vec<u8> {
        let mut tar_buf = Vec::new();
        {
            let mut builder = tar::Builder::new(&mut tar_buf);
            let mut header = tar::Header::new_gnu();
            header.set_path("hello.txt").expect("path");
            header.set_size(5);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append(&header, b"hello".as_slice())
                .expect("append");
            builder.finish().expect("finish tar");
        }
        tar_buf
    }

    #[test]
    fn is_archive_extension_allowlist() {
        assert!(is_archive_extension("backup.zip"));
        assert!(is_archive_extension("BACKUP.ZIP"));
        assert!(is_archive_extension("a.tar"));
        assert!(is_archive_extension("a.tar.gz"));
        assert!(is_archive_extension("a.tgz"));
        assert!(!is_archive_extension("a.txt"));
        assert!(!is_archive_extension("a.gz"));
        assert!(!is_archive_extension("notar"));
    }

    #[test]
    fn zip_magic_confirms_zip() {
        let eocd = empty_zip_bytes();
        assert_eq!(&eocd[..4], &[0x50, 0x4b, 0x05, 0x06]);
        let vfs = BytesProvider::with_file("/backup.zip", eocd);
        assert_eq!(
            sniff_archive(&vfs, &vp("/backup.zip")).expect("eocd zip"),
            ArchiveKind::Zip
        );

        let local = zip_local_header_prefix();
        assert_eq!(&local[..4], &[0x50, 0x4b, 0x03, 0x04]);
        let vfs = BytesProvider::with_file("/data.zip", local);
        assert_eq!(
            sniff_archive(&vfs, &vp("/data.zip")).expect("local-header zip"),
            ArchiveKind::Zip
        );
    }

    #[test]
    fn extension_match_with_wrong_magic_fails() {
        let garbage = b"not a zip file at all".to_vec();
        assert_ne!(&garbage[..2], b"PK", "fixture must not look like zip magic");
        let vfs = BytesProvider::with_file("/fake.zip", garbage);
        let err = sniff_archive(&vfs, &vp("/fake.zip")).expect_err("wrong magic");
        assert!(
            matches!(err, VfsError::InvalidInput { .. }),
            "wrong magic must be typed InvalidInput, got {err:?}"
        );
    }

    #[test]
    fn tar_gzip_is_one_kind() {
        let bytes = tar_gz_bytes();
        assert_eq!(&bytes[..2], &[0x1f, 0x8b], "fixture must be gzip");
        for name in ["/archive.tar.gz", "/archive.tgz"] {
            let vfs = BytesProvider::with_file(name, bytes.clone());
            assert_eq!(
                sniff_archive(&vfs, &vp(name)).expect("tar.gz sniff"),
                ArchiveKind::TarGz,
                "{name}"
            );
        }
    }

    #[test]
    fn plain_tar_magic_confirms_tar() {
        let bytes = plain_tar_bytes();
        assert!(
            bytes.len() > 262 && &bytes[257..262] == b"ustar",
            "fixture must carry ustar magic"
        );
        let vfs = BytesProvider::with_file("/plain.tar", bytes);
        assert_eq!(
            sniff_archive(&vfs, &vp("/plain.tar")).expect("tar sniff"),
            ArchiveKind::Tar
        );
    }

    #[test]
    fn non_allowlisted_extension_is_not_sniffed_as_archive() {
        let zip = empty_zip_bytes();
        let vfs = BytesProvider::with_file("/backup.txt", zip);
        let err = sniff_archive(&vfs, &vp("/backup.txt")).expect_err("not allowlisted");
        assert!(matches!(err, VfsError::InvalidInput { .. }));
        assert!(!is_archive_extension("backup.txt"));
    }
}
