//! Tar / tar.gz-backed [`VfsProvider`] with rewrite-on-commit publish.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use tar::{Archive, Builder, EntryType, Header};

use super::sniff::ArchiveKind;
use crate::error::{Result, VfsError};
use crate::name::VfsName;
use crate::provider::{
    unsupported, Capabilities, DeleteMode, DirEntry, FileType, ListOptions, ListingStream,
    Metadata, ReadHandle, ReadSource, RenameOptions, StagingTag, VfsProvider, WatchStream,
    WriteHandle, WriteOptions, WriteSink,
};
use crate::vpath::VPath;

/// Shared state for [`TarArchiveProvider`] and in-flight write sinks.
struct TarInner {
    parent: Arc<dyn VfsProvider + Send + Sync>,
    archive_path: VPath,
    /// When true, the parent blob is gzip-compressed tar ([`ArchiveKind::TarGz`]).
    gzip: bool,
}

/// One member in the in-memory tar index used for list/read/rewrite.
#[derive(Clone)]
struct TarMember {
    /// Archive-relative path without a trailing slash.
    key: String,
    is_dir: bool,
    data: Vec<u8>,
}

/// Archive provider over a tar or tar.gz file living on a parent [`VfsProvider`].
///
/// Relative paths are tar member paths (`/` is the archive root). Mutations
/// rebuild the archive and replace the blob on the parent only on success.
/// Compound `.tar.gz` / `.tgz` is one provider ([`ArchiveKind::TarGz`]).
pub struct TarArchiveProvider {
    inner: Arc<TarInner>,
}

impl TarArchiveProvider {
    /// Open a tar / tar.gz file at `archive_path` on `parent`.
    ///
    /// `kind` must be [`ArchiveKind::Tar`] or [`ArchiveKind::TarGz`]. Other
    /// kinds are treated as plain tar (callers should sniff first).
    pub fn new(
        parent: Arc<dyn VfsProvider + Send + Sync>,
        archive_path: VPath,
        kind: ArchiveKind,
    ) -> Self {
        Self {
            inner: Arc::new(TarInner {
                parent,
                archive_path,
                gzip: matches!(kind, ArchiveKind::TarGz),
            }),
        }
    }

    /// Absolute path of the archive file on the parent provider.
    pub fn archive_path(&self) -> &VPath {
        &self.inner.archive_path
    }

    fn load_bytes(inner: &TarInner) -> Result<Vec<u8>> {
        let mut handle = inner.parent.read(&inner.archive_path)?;
        let mut bytes = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = handle.read(&mut buf)?;
            if n == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..n]);
        }
        Ok(bytes)
    }

    fn decode_tar_bytes(inner: &TarInner, blob: &[u8]) -> Result<Vec<u8>> {
        if !inner.gzip {
            return Ok(blob.to_vec());
        }
        let mut decoder = GzDecoder::new(blob);
        let mut tar_bytes = Vec::new();
        decoder
            .read_to_end(&mut tar_bytes)
            .map_err(|err| map_tar_io(&err, &inner.archive_path.display()))?;
        Ok(tar_bytes)
    }

    fn encode_publish_bytes(inner: &TarInner, tar_bytes: &[u8]) -> Result<Vec<u8>> {
        if !inner.gzip {
            return Ok(tar_bytes.to_vec());
        }
        let mut out = Vec::new();
        {
            let mut encoder = GzEncoder::new(&mut out, Compression::default());
            encoder
                .write_all(tar_bytes)
                .map_err(|err| map_tar_io(&err, &inner.archive_path.display()))?;
            encoder
                .finish()
                .map_err(|err| map_tar_io(&err, &inner.archive_path.display()))?;
        }
        Ok(out)
    }

    fn load_members(inner: &TarInner) -> Result<Vec<TarMember>> {
        let blob = Self::load_bytes(inner)?;
        let tar_bytes = Self::decode_tar_bytes(inner, &blob)?;
        parse_members(&tar_bytes)
    }

    fn member_key(path: &VPath) -> String {
        path.segments()
            .iter()
            .map(VfsName::display)
            .collect::<Vec<_>>()
            .join("/")
    }

    /// ustar `Header::set_path` accepts at most 100 bytes for a file name.
    /// Display form is `"/" + member_key`, so the refuse threshold is 101
    /// characters — matching [`Expectations::max_path_len`] for this provider.
    fn ensure_path_within_limit(path: &VPath) -> Result<()> {
        const MAX_DISPLAY_LEN: usize = 101;
        let display = path.display();
        if display.len() > MAX_DISPLAY_LEN {
            return Err(VfsError::InvalidInput {
                message: format!(
                    "path length {} exceeds tar member-name limit of {MAX_DISPLAY_LEN} characters",
                    display.len()
                ),
            });
        }
        Ok(())
    }

    fn publish_bytes(inner: &TarInner, bytes: &[u8]) -> Result<()> {
        let mut handle = inner
            .parent
            .write(&inner.archive_path, WriteOptions::default())?;
        handle.write_all(bytes)?;
        handle.finish()
    }

    /// Rebuild the archive applying `edit`, then atomically replace the parent blob.
    fn rewrite(inner: &TarInner, edit: TarEdit<'_>) -> Result<()> {
        let mut members = Self::load_members(inner)?;
        apply_edit(&mut members, edit)?;
        Self::publish_members(inner, &members)
    }

    fn publish_members(inner: &TarInner, members: &[TarMember]) -> Result<()> {
        let tar_bytes = build_tar(members)?;
        let blob = Self::encode_publish_bytes(inner, &tar_bytes)?;
        Self::publish_bytes(inner, &blob)
    }
}

/// One archive mutation applied during rewrite-on-commit.
enum TarEdit<'a> {
    UpsertFile {
        key: &'a str,
        bytes: &'a [u8],
    },
    AddDir {
        key: &'a str,
    },
    Delete {
        key: &'a str,
        recursive: bool,
    },
    Rename {
        from: &'a str,
        to: &'a str,
        overwrite: bool,
    },
}

impl VfsProvider for TarArchiveProvider {
    fn kind(&self) -> crate::ProviderKind {
        crate::ProviderKind::Archive
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            list: true,
            metadata: true,
            metadata_no_follow: false,
            read: true,
            read_bounded_no_follow: false,
            write: true,
            mkdir: true,
            delete: true,
            rename: true,
            watch: false,
            atomic_publish: true,
            staged_readback: false,
            fast_copy: false,
            strong_mutation_proof: false,
            undo_backup: false,
            set_mtime: false,
            set_windows_attrs: false,
            set_posix_mode: false,
        }
    }

    fn list(&self, path: &VPath, _opts: ListOptions) -> Result<ListingStream> {
        let members = Self::load_members(&self.inner)?;
        let entries = list_entries(&members, path)?;
        Ok(ListingStream::from_entries(entries))
    }

    fn metadata(&self, path: &VPath) -> Result<Metadata> {
        if path.segments().is_empty() {
            return Ok(Metadata {
                attributes: Default::default(),
                object_identity: None,
                file_type: FileType::Dir,
                is_hidden: false,
                size: 0,
                mtime: None,
            });
        }
        let members = Self::load_members(&self.inner)?;
        let key = Self::member_key(path);
        lookup_metadata(&members, path, &key)
    }

    fn read(&self, path: &VPath) -> Result<ReadHandle> {
        if path.segments().is_empty() {
            return Err(VfsError::IsADirectory {
                path: path.display(),
            });
        }
        let members = Self::load_members(&self.inner)?;
        let key = Self::member_key(path);
        if dir_exists(&members, &key) && !file_exists(&members, &key) {
            return Err(VfsError::IsADirectory {
                path: path.display(),
            });
        }
        let Some(member) = members.iter().find(|m| m.key == key && !m.is_dir) else {
            return Err(VfsError::NotFound {
                path: path.display(),
            });
        };
        Ok(ReadHandle::new(Box::new(BytesSource {
            bytes: member.data.clone(),
            pos: 0,
        })))
    }

    fn write(&self, path: &VPath, opts: WriteOptions) -> Result<WriteHandle> {
        if path.segments().is_empty() {
            return Err(VfsError::InvalidInput {
                message: "cannot write over the archive root".to_owned(),
            });
        }
        Self::ensure_path_within_limit(path)?;
        let members = Self::load_members(&self.inner)?;
        let key = Self::member_key(path);

        if path.segments().len() > 1 {
            let parent_key = Self::member_key(&VPath::from_segments(
                path.segments()[..path.segments().len() - 1].to_vec(),
            ));
            if !dir_exists(&members, &parent_key) {
                if file_exists(&members, &parent_key) {
                    return Err(VfsError::NotADirectory {
                        path: format!("/{parent_key}"),
                    });
                }
                return Err(VfsError::NotFound {
                    path: format!("/{parent_key}"),
                });
            }
        }

        if dir_exists(&members, &key) && !file_exists(&members, &key) {
            return Err(VfsError::IsADirectory {
                path: path.display(),
            });
        }

        Ok(WriteHandle::new(Box::new(TarWriteSink {
            inner: Arc::clone(&self.inner),
            member_key: key,
            buffer: Vec::new(),
            done: false,
            no_replace: opts.no_replace,
        })))
    }

    fn discard_incomplete(&self, dest: &VPath, tag: &StagingTag) -> Result<()> {
        let _ = (dest, tag);
        Ok(())
    }

    fn mkdir(&self, path: &VPath) -> Result<()> {
        if path.segments().is_empty() {
            return Err(VfsError::AlreadyExists {
                path: path.display(),
            });
        }
        Self::ensure_path_within_limit(path)?;
        // Directory headers append a trailing `/`, so the ustar name field
        // holds one fewer byte than a file at the same display length.
        let key = Self::member_key(path);
        if key.len() > 99 {
            return Err(VfsError::InvalidInput {
                message: format!(
                    "directory path length {} exceeds tar member-name limit for directories",
                    path.display().len()
                ),
            });
        }
        let members = Self::load_members(&self.inner)?;

        if dir_exists(&members, &key) || file_exists(&members, &key) {
            return Err(VfsError::AlreadyExists {
                path: path.display(),
            });
        }

        if path.segments().len() > 1 {
            let parent_key = Self::member_key(&VPath::from_segments(
                path.segments()[..path.segments().len() - 1].to_vec(),
            ));
            if !dir_exists(&members, &parent_key) {
                if file_exists(&members, &parent_key) {
                    return Err(VfsError::NotADirectory {
                        path: format!("/{parent_key}"),
                    });
                }
                return Err(VfsError::NotFound {
                    path: format!("/{parent_key}"),
                });
            }
        }

        Self::rewrite(&self.inner, TarEdit::AddDir { key: &key })
    }

    fn delete(&self, path: &VPath, mode: DeleteMode) -> Result<()> {
        if path.segments().is_empty() {
            return Err(VfsError::InvalidInput {
                message: "cannot delete the archive root".to_owned(),
            });
        }
        let members = Self::load_members(&self.inner)?;
        let key = Self::member_key(path);
        let is_dir = dir_exists(&members, &key);
        let is_file = file_exists(&members, &key);
        if !is_dir && !is_file {
            return Err(VfsError::NotFound {
                path: path.display(),
            });
        }
        if mode == DeleteMode::EmptyDirectory && (!is_dir || is_file) {
            return Err(VfsError::NotADirectory {
                path: path.display(),
            });
        }
        if is_dir && !is_file {
            if mode != DeleteMode::Recursive && dir_has_children(&members, &key) {
                return Err(VfsError::DirectoryNotEmpty {
                    path: path.display(),
                });
            }
            Self::rewrite(
                &self.inner,
                TarEdit::Delete {
                    key: &key,
                    recursive: mode == DeleteMode::Recursive,
                },
            )
        } else {
            Self::rewrite(
                &self.inner,
                TarEdit::Delete {
                    key: &key,
                    recursive: false,
                },
            )
        }
    }

    fn rename(&self, from: &VPath, to: &VPath, opts: RenameOptions) -> Result<()> {
        if from.segments().is_empty() {
            return Err(VfsError::InvalidInput {
                message: "cannot rename the archive root".to_owned(),
            });
        }
        if from == to {
            return Ok(());
        }
        Self::ensure_path_within_limit(to)?;
        if to.segments().len() > from.segments().len()
            && to.segments()[..from.segments().len()] == *from.segments()
        {
            return Err(VfsError::InvalidInput {
                message: format!(
                    "cannot rename {} into its descendant {}",
                    from.display(),
                    to.display()
                ),
            });
        }

        let members = Self::load_members(&self.inner)?;
        let from_key = Self::member_key(from);
        let to_key = Self::member_key(to);

        let from_is_dir = dir_exists(&members, &from_key);
        let from_is_file = file_exists(&members, &from_key);
        if !from_is_dir && !from_is_file {
            return Err(VfsError::NotFound {
                path: from.display(),
            });
        }
        if to.segments().len() > 1 {
            let parent_key = Self::member_key(&VPath::from_segments(
                to.segments()[..to.segments().len() - 1].to_vec(),
            ));
            if !dir_exists(&members, &parent_key) {
                return Err(VfsError::NotFound {
                    path: format!("/{parent_key}"),
                });
            }
        }

        let to_is_dir = dir_exists(&members, &to_key);
        let to_is_file = file_exists(&members, &to_key);
        if (to_is_dir || to_is_file) && (to_is_dir || from_is_dir || !opts.overwrite) {
            return Err(VfsError::AlreadyExists { path: to.display() });
        }

        Self::rewrite(
            &self.inner,
            TarEdit::Rename {
                from: &from_key,
                to: &to_key,
                overwrite: opts.overwrite,
            },
        )
    }

    fn watch(&self, path: &VPath) -> Result<WatchStream> {
        let _ = path;
        unsupported("watch")
    }

    fn to_os_path(&self, path: &VPath) -> Result<PathBuf> {
        let _ = path;
        unsupported("to_os_path")
    }
}

/// In-memory staging sink; publishes by rewriting the parent archive on finish.
struct TarWriteSink {
    inner: Arc<TarInner>,
    member_key: String,
    buffer: Vec<u8>,
    done: bool,
    /// [`WriteOptions::no_replace`]: an entry at `member_key` when the
    /// archive is rewritten refuses the publish.
    no_replace: bool,
}

impl TarWriteSink {
    fn ensure_open(&self) -> Result<()> {
        if self.done {
            Err(VfsError::InvalidInput {
                message: "write handle used after it was completed or abandoned".to_owned(),
            })
        } else {
            Ok(())
        }
    }
}

impl WriteSink for TarWriteSink {
    fn write_chunk(&mut self, buf: &[u8]) -> Result<usize> {
        self.ensure_open()?;
        self.buffer.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn finish(&mut self) -> Result<()> {
        self.ensure_open()?;
        self.done = true;
        let bytes = std::mem::take(&mut self.buffer);
        // Re-check at publish against the same members the rewrite starts
        // from, so the check and the publication see one archive state: the
        // name was free when write opened, but a concurrent mkdir or write may
        // have claimed it. Replacing a directory with a file would violate
        // the atomic-publish contract; replacing anything violates no-replace.
        // The buffered bytes are the whole staged artefact, already dropped.
        let mut members = TarArchiveProvider::load_members(&self.inner)?;
        let is_dir = dir_exists(&members, &self.member_key);
        let is_file = file_exists(&members, &self.member_key);
        if self.no_replace && (is_dir || is_file) {
            return Err(VfsError::AlreadyExists {
                path: format!("/{}", self.member_key),
            });
        }
        if is_dir && !is_file {
            return Err(VfsError::IsADirectory {
                path: format!("/{}", self.member_key),
            });
        }
        apply_edit(
            &mut members,
            TarEdit::UpsertFile {
                key: &self.member_key,
                bytes: &bytes,
            },
        )?;
        TarArchiveProvider::publish_members(&self.inner, &members)
    }

    fn abandon(&mut self) {
        self.done = true;
        self.buffer.clear();
    }
}

struct BytesSource {
    bytes: Vec<u8>,
    pos: usize,
}

impl ReadSource for BytesSource {
    fn read_chunk(&mut self, buf: &mut [u8]) -> Result<usize> {
        let remain = self.bytes.len().saturating_sub(self.pos);
        let n = remain.min(buf.len());
        buf[..n].copy_from_slice(&self.bytes[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

fn parse_members(tar_bytes: &[u8]) -> Result<Vec<TarMember>> {
    let mut archive = Archive::new(Cursor::new(tar_bytes));
    let mut members = Vec::new();
    let entries = archive.entries().map_err(|err| map_tar_io(&err, "/"))?;
    for entry in entries {
        let mut entry = entry.map_err(|err| map_tar_io(&err, "/"))?;
        let path = entry
            .path()
            .map_err(|err| map_tar_io(&err, "/"))?
            .to_string_lossy()
            .replace('\\', "/");
        let path = path.trim_start_matches("./");
        if path.is_empty() || path == "." {
            continue;
        }
        let is_dir = entry.header().entry_type().is_dir() || path.ends_with('/');
        let key = path.trim_end_matches('/').to_owned();
        if key.is_empty() {
            continue;
        }
        let mut data = Vec::new();
        if !is_dir {
            entry
                .read_to_end(&mut data)
                .map_err(|err| map_tar_io(&err, &key))?;
        }
        members.push(TarMember { key, is_dir, data });
    }
    Ok(members)
}

fn build_tar(members: &[TarMember]) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    {
        let mut builder = Builder::new(&mut buf);
        for member in members {
            let mut header = Header::new_gnu();
            if member.is_dir {
                let path = format!("{}/", member.key);
                header
                    .set_path(&path)
                    .map_err(|err| map_tar_io(&err, &member.key))?;
                header.set_entry_type(EntryType::Directory);
                header.set_size(0);
                header.set_mode(0o755);
                header.set_cksum();
                builder
                    .append(&header, std::io::empty())
                    .map_err(|err| map_tar_io(&err, &member.key))?;
            } else {
                header
                    .set_path(&member.key)
                    .map_err(|err| map_tar_io(&err, &member.key))?;
                header.set_entry_type(EntryType::Regular);
                header.set_size(member.data.len() as u64);
                header.set_mode(0o644);
                header.set_cksum();
                builder
                    .append(&header, member.data.as_slice())
                    .map_err(|err| map_tar_io(&err, &member.key))?;
            }
        }
        builder.finish().map_err(|err| map_tar_io(&err, "/"))?;
    }
    Ok(buf)
}

fn apply_edit(members: &mut Vec<TarMember>, edit: TarEdit<'_>) -> Result<()> {
    match edit {
        TarEdit::UpsertFile { key, bytes } => {
            members.retain(|m| m.key != key);
            members.push(TarMember {
                key: key.to_owned(),
                is_dir: false,
                data: bytes.to_vec(),
            });
        }
        TarEdit::AddDir { key } => {
            members.push(TarMember {
                key: key.to_owned(),
                is_dir: true,
                data: Vec::new(),
            });
        }
        TarEdit::Delete { key, recursive } => {
            let prefix = format!("{key}/");
            members.retain(|m| {
                if m.key == key {
                    return false;
                }
                if recursive && m.key.starts_with(&prefix) {
                    return false;
                }
                true
            });
        }
        TarEdit::Rename {
            from,
            to,
            overwrite,
        } => {
            let from_prefix = format!("{from}/");
            let to_prefix = format!("{to}/");
            if overwrite {
                members.retain(|m| m.key != to && !m.key.starts_with(&to_prefix));
            }
            for member in members.iter_mut() {
                if member.key == from {
                    member.key = to.to_owned();
                } else if let Some(rest) = member.key.strip_prefix(&from_prefix) {
                    member.key = format!("{to_prefix}{rest}");
                }
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum ChildKind {
    Dir,
    File { size: u64 },
}

fn list_entries(members: &[TarMember], path: &VPath) -> Result<Vec<DirEntry>> {
    let prefix = TarArchiveProvider::member_key(path);
    if !prefix.is_empty() {
        if file_exists(members, &prefix) && !dir_exists(members, &prefix) {
            return Err(VfsError::NotADirectory {
                path: path.display(),
            });
        }
        if !dir_exists(members, &prefix) {
            return Err(VfsError::NotFound {
                path: path.display(),
            });
        }
    }

    let prefix_slash = if prefix.is_empty() {
        String::new()
    } else {
        format!("{prefix}/")
    };

    let mut children: BTreeMap<String, ChildKind> = BTreeMap::new();
    for member in members {
        let rest = if prefix_slash.is_empty() {
            member.key.as_str()
        } else if let Some(r) = member.key.strip_prefix(&prefix_slash) {
            r
        } else {
            continue;
        };
        if rest.is_empty() {
            continue;
        }
        let Some((child, kind)) = child_from_rest(rest, member.is_dir, member.data.len() as u64)
        else {
            continue;
        };
        match children.get(child) {
            Some(ChildKind::Dir) => {}
            Some(ChildKind::File { .. }) if matches!(kind, ChildKind::Dir) => {
                children.insert(child.to_owned(), ChildKind::Dir);
            }
            None => {
                children.insert(child.to_owned(), kind);
            }
            Some(ChildKind::File { .. }) => {}
        }
    }

    Ok(children
        .into_iter()
        .map(|(name, kind)| DirEntry {
            name: VfsName::from(name.as_str()),
            metadata: match kind {
                ChildKind::Dir => Metadata {
                    attributes: Default::default(),
                    object_identity: None,
                    file_type: FileType::Dir,
                    is_hidden: name.starts_with('.'),
                    size: 0,
                    mtime: None,
                },
                ChildKind::File { size } => Metadata {
                    attributes: Default::default(),
                    object_identity: None,
                    file_type: FileType::File,
                    is_hidden: name.starts_with('.'),
                    size,
                    mtime: None,
                },
            },
        })
        .collect())
}

fn child_from_rest(rest: &str, entry_is_dir: bool, size: u64) -> Option<(&str, ChildKind)> {
    if let Some((first, rem)) = rest.split_once('/') {
        if first.is_empty() {
            return None;
        }
        let _ = rem;
        Some((first, ChildKind::Dir))
    } else if entry_is_dir {
        Some((rest, ChildKind::Dir))
    } else {
        Some((rest, ChildKind::File { size }))
    }
}

fn lookup_metadata(members: &[TarMember], path: &VPath, key: &str) -> Result<Metadata> {
    if dir_exists(members, key) {
        return Ok(Metadata {
            attributes: Default::default(),
            object_identity: None,
            file_type: FileType::Dir,
            is_hidden: path
                .segments()
                .last()
                .is_some_and(|n| n.display().starts_with('.')),
            size: 0,
            mtime: None,
        });
    }
    if let Some(member) = members.iter().find(|m| m.key == key && !m.is_dir) {
        return Ok(Metadata {
            attributes: Default::default(),
            object_identity: None,
            file_type: FileType::File,
            is_hidden: path
                .segments()
                .last()
                .is_some_and(|n| n.display().starts_with('.')),
            size: member.data.len() as u64,
            mtime: None,
        });
    }
    Err(VfsError::NotFound {
        path: path.display(),
    })
}

fn dir_exists(members: &[TarMember], key: &str) -> bool {
    let prefix = format!("{key}/");
    members
        .iter()
        .any(|m| (m.key == key && m.is_dir) || m.key.starts_with(&prefix))
}

fn dir_has_children(members: &[TarMember], key: &str) -> bool {
    let prefix = format!("{key}/");
    members.iter().any(|m| m.key.starts_with(&prefix))
}

fn file_exists(members: &[TarMember], key: &str) -> bool {
    members.iter().any(|m| m.key == key && !m.is_dir)
}

fn map_tar_io(err: &std::io::Error, path: &str) -> VfsError {
    // Truncated / corrupt archives surface as IO errors from the tar crate.
    // Prefer InvalidInput so callers can treat malformed archives uniformly.
    let kind = err.kind();
    if matches!(
        kind,
        std::io::ErrorKind::UnexpectedEof
            | std::io::ErrorKind::InvalidData
            | std::io::ErrorKind::InvalidInput
            | std::io::ErrorKind::Other
    ) {
        VfsError::InvalidInput {
            message: format!("invalid tar at {path}: {err}"),
        }
    } else {
        VfsError::Io {
            message: format!("{path}: {err}"),
        }
    }
}
