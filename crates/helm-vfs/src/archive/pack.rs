//! Create a new zip/tar/tar.gz/7z archive from source files on a [`VfsProvider`].
//!
//! Encode builds the archive in memory, then publishes through
//! [`VfsProvider::write`] + [`WriteHandle::finish`] so a cancelled or failed
//! pack never leaves a half-written blob at the destination path.

use std::io::{Cursor, Write};

use flate2::write::GzEncoder;
use flate2::Compression;
use tar::{Builder, EntryType, Header};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::error::{Result, VfsError};
use crate::name::VfsName;
use crate::provider::{VfsProvider, WriteOptions};
use crate::vpath::VPath;

use super::sevenz_pack::encode_sevenz;
use super::sniff::{candidate_kind, ArchiveKind};

/// One source file to include under `member_name` inside the archive.
#[derive(Debug, Clone, Copy)]
pub struct PackInput<'a> {
    /// Path inside the archive (`a.txt`, `nested/b.txt`, …).
    pub member_name: &'a str,
    /// Absolute path to read from `provider`.
    pub source: &'a VPath,
}

/// Map a destination filename to a packable [`ArchiveKind`].
///
/// Returns `None` for `.rar` and unknown extensions.
pub fn pack_kind_from_name(name: &str) -> Option<ArchiveKind> {
    candidate_kind(name).filter(|kind| {
        matches!(
            kind,
            ArchiveKind::Zip | ArchiveKind::Tar | ArchiveKind::TarGz | ArchiveKind::SevenZ
        )
    })
}

/// Derive archive member names by stripping the common parent of `sources`.
///
/// `/src/a.txt` + `/src/b.txt` → `a.txt`, `b.txt`. Nested files keep their
/// relative path under that parent.
pub fn member_names_for_sources(sources: &[&VPath]) -> Vec<String> {
    if sources.is_empty() {
        return Vec::new();
    }
    let mut prefix_len = sources[0].segments().len().saturating_sub(1);
    for source in &sources[1..] {
        let segs = source.segments();
        let shared = segs
            .iter()
            .zip(sources[0].segments())
            .take_while(|(a, b)| a == b)
            .count();
        // Keep at least the final segment of each source as the member name.
        let max_strip = segs.len().saturating_sub(1);
        prefix_len = prefix_len.min(shared).min(max_strip);
    }
    sources
        .iter()
        .map(|source| {
            source.segments()[prefix_len..]
                .iter()
                .map(VfsName::display)
                .collect::<Vec<_>>()
                .join("/")
        })
        .collect()
}

/// Read sources, encode an archive, and atomically publish at `destination`.
///
/// `interrupt` is polled before each source read and before publish. When it
/// returns `true`, this returns [`VfsError::Other`] with an empty message so
/// callers can map it to an interruption without publishing.
///
/// `progress` receives cumulative member bytes after each source is read.
///
/// `write_opts` is forwarded to [`VfsProvider::write`] on publish — callers that
/// may be killed mid-publish must supply a [`WriteOptions::staging_tag`] so
/// recovery can [`VfsProvider::discard_incomplete`] the orphan (same contract
/// as a tagged copy).
pub fn pack_and_publish(
    provider: &dyn VfsProvider,
    inputs: &[PackInput<'_>],
    destination: &VPath,
    kind: ArchiveKind,
    interrupt: &dyn Fn() -> bool,
    progress: Option<&(dyn Fn(u64) + Sync)>,
    write_opts: WriteOptions,
) -> Result<u64> {
    pack_and_publish_with_proof(
        provider,
        inputs,
        destination,
        kind,
        interrupt,
        progress,
        write_opts,
    )
    .map(|publication| publication.source_bytes)
}

/// Result of packing and publishing one archive without rereading it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackPublication {
    /// Total source-member bytes consumed.
    pub source_bytes: u64,
    /// Proof derived by the provider while the archive bytes were published.
    pub proof: Option<crate::MutationProof>,
}

/// Pack and publish while retaining any proof produced by the write sink.
pub fn pack_and_publish_with_proof(
    provider: &dyn VfsProvider,
    inputs: &[PackInput<'_>],
    destination: &VPath,
    kind: ArchiveKind,
    interrupt: &dyn Fn() -> bool,
    progress: Option<&(dyn Fn(u64) + Sync)>,
    write_opts: WriteOptions,
) -> Result<PackPublication> {
    if inputs.is_empty() {
        return Err(VfsError::InvalidInput {
            message: "pack requires at least one member".to_owned(),
        });
    }

    let mut members: Vec<(String, Vec<u8>)> = Vec::with_capacity(inputs.len());
    let mut total: u64 = 0;
    for input in inputs {
        if interrupt() {
            return Err(interrupted());
        }
        if input.member_name.is_empty() {
            return Err(VfsError::InvalidInput {
                message: "pack member name must not be empty".to_owned(),
            });
        }
        let bytes = read_all(provider, input.source)?;
        total = total.saturating_add(bytes.len() as u64);
        members.push((input.member_name.to_owned(), bytes));
        if let Some(sink) = progress {
            sink(total);
        }
    }

    if interrupt() {
        return Err(interrupted());
    }

    let blob = encode_archive(kind, &members, destination)?;

    if interrupt() {
        return Err(interrupted());
    }

    let mut writer = provider.write(destination, write_opts)?;
    writer.write_all(&blob)?;
    if interrupt() {
        return Err(interrupted());
    }
    let publication = writer.finish_with_proof()?;
    Ok(PackPublication {
        source_bytes: total,
        proof: publication.proof,
    })
}

fn encode_archive(
    kind: ArchiveKind,
    members: &[(String, Vec<u8>)],
    destination: &VPath,
) -> Result<Vec<u8>> {
    match kind {
        ArchiveKind::Zip => encode_zip(members),
        ArchiveKind::Tar => encode_tar(members),
        ArchiveKind::TarGz => encode_gzip(&encode_tar(members)?, destination),
        ArchiveKind::SevenZ => encode_sevenz(members),
        ArchiveKind::Rar
        | ArchiveKind::TarXz
        | ArchiveKind::TarZstd
        | ArchiveKind::TarBzip2
        | ArchiveKind::Iso => Err(VfsError::InvalidInput {
            message: format!("pack does not support {kind:?} destinations"),
        }),
    }
}

fn interrupted() -> VfsError {
    VfsError::Other {
        message: String::new(),
    }
}

fn read_all(provider: &dyn VfsProvider, path: &VPath) -> Result<Vec<u8>> {
    let mut reader = provider.read(path)?;
    let mut bytes = Vec::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
    }
    Ok(bytes)
}

fn encode_zip(members: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut out);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        for (name, bytes) in members {
            writer
                .start_file(name.as_str(), opts)
                .map_err(|err| VfsError::Io {
                    message: format!("zip member {name}: {err}"),
                })?;
            writer.write_all(bytes).map_err(|err| VfsError::Io {
                message: format!("zip member {name}: {err}"),
            })?;
        }
        writer.finish().map_err(|err| VfsError::Io {
            message: format!("zip finish: {err}"),
        })?;
    }
    Ok(out.into_inner())
}

fn encode_tar(members: &[(String, Vec<u8>)]) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    {
        let mut builder = Builder::new(&mut buf);
        for (name, data) in members {
            let mut header = Header::new_gnu();
            header.set_path(name).map_err(|err| VfsError::Io {
                message: format!("tar member {name}: {err}"),
            })?;
            header.set_entry_type(EntryType::Regular);
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append(&header, data.as_slice())
                .map_err(|err| VfsError::Io {
                    message: format!("tar member {name}: {err}"),
                })?;
        }
        builder.finish().map_err(|err| VfsError::Io {
            message: format!("tar finish: {err}"),
        })?;
    }
    Ok(buf)
}

fn encode_gzip(tar_bytes: &[u8], destination: &VPath) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = GzEncoder::new(&mut out, Compression::default());
        encoder.write_all(tar_bytes).map_err(|err| VfsError::Io {
            message: format!("{}: {err}", destination.display()),
        })?;
        encoder.finish().map_err(|err| VfsError::Io {
            message: format!("{}: {err}", destination.display()),
        })?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;
    use crate::vpath::VPath;

    fn vp(path: &str) -> VPath {
        VPath::parse(path).expect("valid path")
    }

    #[test]
    fn member_names_strip_common_parent() {
        let a = vp("/src/a.txt");
        let b = vp("/src/b.txt");
        let names = member_names_for_sources(&[&a, &b]);
        assert_eq!(names, vec!["a.txt".to_string(), "b.txt".to_string()]);
    }

    #[test]
    fn member_names_keep_nested_relative_paths() {
        let a = vp("/src/a.txt");
        let b = vp("/src/nested/b.txt");
        let names = member_names_for_sources(&[&a, &b]);
        assert_eq!(names, vec!["a.txt".to_string(), "nested/b.txt".to_string()]);
    }

    #[test]
    fn pack_kind_recognises_compound_and_zip() {
        assert_eq!(pack_kind_from_name("x.tar.gz"), Some(ArchiveKind::TarGz));
        assert_eq!(pack_kind_from_name("x.tgz"), Some(ArchiveKind::TarGz));
        assert_eq!(pack_kind_from_name("x.tar"), Some(ArchiveKind::Tar));
        assert_eq!(pack_kind_from_name("x.zip"), Some(ArchiveKind::Zip));
        assert_eq!(pack_kind_from_name("x.7z"), Some(ArchiveKind::SevenZ));
        assert_eq!(pack_kind_from_name("x.rar"), None);
    }
}
