//! Zip-backed [`VfsProvider`] with rewrite-on-commit publish.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

use zip::read::ZipReadOptions;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::{Result, VfsError};
use crate::name::VfsName;
use crate::provider::{
    unsupported, Capabilities, DeleteMode, DirEntry, FileType, ListOptions, ListingStream,
    Metadata, ReadHandle, ReadSource, RenameOptions, StagingTag, VfsProvider, WatchStream,
    WriteHandle, WriteOptions, WriteSink,
};
use crate::vpath::VPath;

/// Shared state for [`ZipArchiveProvider`] and in-flight write sinks.
struct ZipInner {
    parent: Arc<dyn VfsProvider + Send + Sync>,
    archive_path: VPath,
}

/// Archive provider over a zip file living on a parent [`VfsProvider`].
///
/// Relative paths are zip member paths (`/` is the archive root). Mutations
/// rebuild the archive and replace the blob on the parent only on success.
pub struct ZipArchiveProvider {
    inner: Arc<ZipInner>,
}

impl ZipArchiveProvider {
    /// Open a zip file at `archive_path` on `parent`.
    ///
    /// Does not parse the archive eagerly — listing/reading validate contents.
    pub fn new(parent: Arc<dyn VfsProvider + Send + Sync>, archive_path: VPath) -> Self {
        Self {
            inner: Arc::new(ZipInner {
                parent,
                archive_path,
            }),
        }
    }

    /// Absolute path of the archive file on the parent provider.
    pub fn archive_path(&self) -> &VPath {
        &self.inner.archive_path
    }

    fn load_bytes(inner: &ZipInner) -> Result<Vec<u8>> {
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

    fn open_archive(bytes: Vec<u8>) -> Result<ZipArchive<Cursor<Vec<u8>>>> {
        ZipArchive::new(Cursor::new(bytes)).map_err(|err| map_zip_error(&err, "/"))
    }

    fn member_key(path: &VPath) -> String {
        path.segments()
            .iter()
            .map(VfsName::display)
            .collect::<Vec<_>>()
            .join("/")
    }

    fn publish_bytes(inner: &ZipInner, bytes: &[u8]) -> Result<()> {
        let mut handle = inner
            .parent
            .write(&inner.archive_path, WriteOptions::default())?;
        handle.write_all(bytes)?;
        handle.finish()
    }

    /// Rebuild the archive applying `edit`, then atomically replace the parent blob.
    fn rewrite(inner: &ZipInner, edit: ZipEdit<'_>) -> Result<()> {
        let old = Self::load_bytes(inner)?;
        Self::rewrite_loaded(inner, old, edit)
    }

    fn rewrite_loaded(inner: &ZipInner, old: Vec<u8>, edit: ZipEdit<'_>) -> Result<()> {
        let mut src = Self::open_archive(old)?;
        let mut out = Cursor::new(Vec::new());
        {
            let mut writer = ZipWriter::new(&mut out);
            apply_edit(&mut src, &mut writer, edit)?;
            writer
                .finish()
                .map_err(|err| map_zip_error(&err, &inner.archive_path.display()))?;
        }
        Self::publish_bytes(inner, &out.into_inner())
    }
}

/// One archive mutation applied during rewrite-on-commit.
enum ZipEdit<'a> {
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

impl VfsProvider for ZipArchiveProvider {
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
            fast_copy: false,
            strong_mutation_proof: false,
            undo_backup: false,
        }
    }

    fn list(&self, path: &VPath, _opts: ListOptions) -> Result<ListingStream> {
        let bytes = Self::load_bytes(&self.inner)?;
        let mut archive = Self::open_archive(bytes)?;
        let entries = list_entries(&mut archive, path)?;
        Ok(ListingStream::from_entries(entries))
    }

    fn metadata(&self, path: &VPath) -> Result<Metadata> {
        if path.segments().is_empty() {
            return Ok(Metadata {
                object_identity: None,
                file_type: FileType::Dir,
                is_hidden: false,
                size: 0,
                mtime: None,
            });
        }
        let bytes = Self::load_bytes(&self.inner)?;
        let mut archive = Self::open_archive(bytes)?;
        let key = Self::member_key(path);
        lookup_metadata(&mut archive, path, &key)
    }

    fn read(&self, path: &VPath) -> Result<ReadHandle> {
        if path.segments().is_empty() {
            return Err(VfsError::IsADirectory {
                path: path.display(),
            });
        }
        let bytes = Self::load_bytes(&self.inner)?;
        let mut archive = Self::open_archive(bytes)?;
        let key = Self::member_key(path);
        if dir_exists(&mut archive, &key) && !file_exists(&mut archive, &key) {
            return Err(VfsError::IsADirectory {
                path: path.display(),
            });
        }
        let mut file = match archive.by_name(&key) {
            Ok(f) => f,
            Err(ZipError::FileNotFound) => {
                return Err(VfsError::NotFound {
                    path: path.display(),
                });
            }
            Err(err) => return Err(map_zip_error(&err, &path.display())),
        };
        if file.is_dir() {
            return Err(VfsError::IsADirectory {
                path: path.display(),
            });
        }
        if file.encrypted() {
            return Err(VfsError::Unsupported { op: "read" });
        }
        let mut content = Vec::new();
        file.read_to_end(&mut content).map_err(|err| VfsError::Io {
            message: format!("{}: {err}", path.display()),
        })?;
        Ok(ReadHandle::new(Box::new(BytesSource {
            bytes: content,
            pos: 0,
        })))
    }

    fn write(&self, path: &VPath, opts: WriteOptions) -> Result<WriteHandle> {
        if path.segments().is_empty() {
            return Err(VfsError::InvalidInput {
                message: "cannot write over the archive root".to_owned(),
            });
        }
        let bytes = Self::load_bytes(&self.inner)?;
        let mut archive = Self::open_archive(bytes)?;
        let key = Self::member_key(path);

        // Parent directory must already exist (root always does).
        if path.segments().len() > 1 {
            let parent_key = Self::member_key(&VPath::from_segments(
                path.segments()[..path.segments().len() - 1].to_vec(),
            ));
            if !dir_exists(&mut archive, &parent_key) {
                if file_exists(&mut archive, &parent_key) {
                    return Err(VfsError::NotADirectory {
                        path: format!("/{parent_key}"),
                    });
                }
                return Err(VfsError::NotFound {
                    path: format!("/{parent_key}"),
                });
            }
        }

        if dir_exists(&mut archive, &key) && !file_exists(&mut archive, &key) {
            return Err(VfsError::IsADirectory {
                path: path.display(),
            });
        }

        Ok(WriteHandle::new(Box::new(ZipWriteSink {
            inner: Arc::clone(&self.inner),
            member_key: key,
            buffer: Vec::new(),
            done: false,
            no_replace: opts.no_replace,
        })))
    }

    fn discard_incomplete(&self, dest: &VPath, tag: &StagingTag) -> Result<()> {
        // Staging lives in memory until publish; nothing to discard on the parent.
        let _ = (dest, tag);
        Ok(())
    }

    fn mkdir(&self, path: &VPath) -> Result<()> {
        if path.segments().is_empty() {
            return Err(VfsError::AlreadyExists {
                path: path.display(),
            });
        }
        let bytes = Self::load_bytes(&self.inner)?;
        let mut archive = Self::open_archive(bytes)?;
        let key = Self::member_key(path);

        if dir_exists(&mut archive, &key) || file_exists(&mut archive, &key) {
            return Err(VfsError::AlreadyExists {
                path: path.display(),
            });
        }

        if path.segments().len() > 1 {
            let parent_key = Self::member_key(&VPath::from_segments(
                path.segments()[..path.segments().len() - 1].to_vec(),
            ));
            if !dir_exists(&mut archive, &parent_key) {
                if file_exists(&mut archive, &parent_key) {
                    return Err(VfsError::NotADirectory {
                        path: format!("/{parent_key}"),
                    });
                }
                return Err(VfsError::NotFound {
                    path: format!("/{parent_key}"),
                });
            }
        }

        Self::rewrite(&self.inner, ZipEdit::AddDir { key: &key })
    }

    fn delete(&self, path: &VPath, mode: DeleteMode) -> Result<()> {
        if path.segments().is_empty() {
            return Err(VfsError::InvalidInput {
                message: "cannot delete the archive root".to_owned(),
            });
        }
        let bytes = Self::load_bytes(&self.inner)?;
        let mut archive = Self::open_archive(bytes)?;
        let key = Self::member_key(path);
        let is_dir = dir_exists(&mut archive, &key);
        let is_file = file_exists(&mut archive, &key);
        if !is_dir && !is_file {
            return Err(VfsError::NotFound {
                path: path.display(),
            });
        }
        if is_dir && !is_file {
            if mode == DeleteMode::Single && dir_has_children(&mut archive, &key) {
                return Err(VfsError::DirectoryNotEmpty {
                    path: path.display(),
                });
            }
            Self::rewrite(
                &self.inner,
                ZipEdit::Delete {
                    key: &key,
                    recursive: mode == DeleteMode::Recursive,
                },
            )
        } else {
            Self::rewrite(
                &self.inner,
                ZipEdit::Delete {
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
        // Refuse moving a directory into its own descendant.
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

        let bytes = Self::load_bytes(&self.inner)?;
        let mut archive = Self::open_archive(bytes)?;
        let from_key = Self::member_key(from);
        let to_key = Self::member_key(to);

        let from_is_dir = dir_exists(&mut archive, &from_key);
        let from_is_file = file_exists(&mut archive, &from_key);
        if !from_is_dir && !from_is_file {
            return Err(VfsError::NotFound {
                path: from.display(),
            });
        }
        if to.segments().len() > 1 {
            let parent_key = Self::member_key(&VPath::from_segments(
                to.segments()[..to.segments().len() - 1].to_vec(),
            ));
            if !dir_exists(&mut archive, &parent_key) {
                return Err(VfsError::NotFound {
                    path: format!("/{parent_key}"),
                });
            }
        }

        let to_is_dir = dir_exists(&mut archive, &to_key);
        let to_is_file = file_exists(&mut archive, &to_key);
        if (to_is_dir || to_is_file) && (to_is_dir || from_is_dir || !opts.overwrite) {
            return Err(VfsError::AlreadyExists { path: to.display() });
        }

        Self::rewrite(
            &self.inner,
            ZipEdit::Rename {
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
struct ZipWriteSink {
    inner: Arc<ZipInner>,
    member_key: String,
    buffer: Vec<u8>,
    done: bool,
    /// [`WriteOptions::no_replace`]: an entry at `member_key` when the
    /// archive is rewritten refuses the publish.
    no_replace: bool,
}

impl ZipWriteSink {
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

impl WriteSink for ZipWriteSink {
    fn write_chunk(&mut self, buf: &[u8]) -> Result<usize> {
        self.ensure_open()?;
        self.buffer.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn finish(&mut self) -> Result<()> {
        self.ensure_open()?;
        self.done = true;
        let bytes = std::mem::take(&mut self.buffer);
        // Re-check at publish against the same blob the rewrite starts from,
        // so the check and the publication see one archive state: the name
        // was free when write opened, but a concurrent mkdir or write may have
        // claimed it. Replacing a directory with a file would violate the
        // atomic-publish contract; replacing anything violates no-replace.
        // The buffered bytes are the whole staged artefact, already dropped.
        let blob = ZipArchiveProvider::load_bytes(&self.inner)?;
        let (is_dir, is_file) = {
            let mut archive = ZipArchiveProvider::open_archive(blob.clone())?;
            (
                dir_exists(&mut archive, &self.member_key),
                file_exists(&mut archive, &self.member_key),
            )
        };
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
        ZipArchiveProvider::rewrite_loaded(
            &self.inner,
            blob,
            ZipEdit::UpsertFile {
                key: &self.member_key,
                bytes: &bytes,
            },
        )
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

fn apply_edit<R: Read + std::io::Seek, W: Write + std::io::Seek>(
    src: &mut ZipArchive<R>,
    writer: &mut ZipWriter<W>,
    edit: ZipEdit<'_>,
) -> Result<()> {
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    match edit {
        ZipEdit::UpsertFile { key, bytes } => {
            let dir_name = format!("{key}/");
            copy_except(src, writer, |name| name == key || name == dir_name)?;
            writer
                .start_file(key, opts)
                .map_err(|err| map_zip_error(&err, key))?;
            writer.write_all(bytes).map_err(|err| VfsError::Io {
                message: format!("{key}: {err}"),
            })?;
        }
        ZipEdit::AddDir { key } => {
            let dir_name = format!("{key}/");
            copy_except(src, writer, |name| name == dir_name)?;
            writer
                .add_directory(dir_name, opts)
                .map_err(|err| map_zip_error(&err, key))?;
        }
        ZipEdit::Delete { key, recursive } => {
            let dir_prefix = format!("{key}/");
            copy_except(src, writer, |name| {
                if name == key || name == dir_prefix {
                    return true;
                }
                recursive && name.starts_with(&dir_prefix)
            })?;
        }
        ZipEdit::Rename {
            from,
            to,
            overwrite,
        } => {
            let from_dir = format!("{from}/");
            let to_dir = format!("{to}/");
            // Drop destination when overwriting a file.
            copy_except(src, writer, |name| {
                if overwrite && (name == to || name == to_dir) {
                    return true;
                }
                name == from || name == from_dir || name.starts_with(&from_dir)
            })?;
            // Re-add renamed entries from a second pass over a fresh view —
            // we already skipped them; re-open names from the skip set by
            // reading indices we still need. Simpler: gather rename pairs first.
            let mut renames: Vec<(String, String)> = Vec::new();
            for i in 0..src.len() {
                let file = open_entry(src, i)?;
                let name = file.name().to_owned();
                if name == from {
                    renames.push((name.clone(), to.to_owned()));
                } else if name == from_dir {
                    renames.push((name.clone(), to_dir.clone()));
                } else if let Some(rest) = name.strip_prefix(&from_dir) {
                    renames.push((name.clone(), format!("{to_dir}{rest}")));
                }
            }
            for (old_name, new_name) in renames {
                let file = open_entry_by_name(src, &old_name)?;
                if file.encrypted() {
                    return Err(VfsError::Unsupported { op: "rename" });
                }
                writer
                    .raw_copy_file_rename(file, new_name)
                    .map_err(|err| map_zip_error(&err, from))?;
            }
        }
    }
    Ok(())
}

fn copy_except<R, W, F>(src: &mut ZipArchive<R>, writer: &mut ZipWriter<W>, skip: F) -> Result<()>
where
    R: Read + std::io::Seek,
    W: Write + std::io::Seek,
    F: Fn(&str) -> bool,
{
    let names: Vec<String> = (0..src.len())
        .filter_map(|i| open_entry(src, i).ok().map(|f| f.name().to_owned()))
        .collect();
    for name in names {
        if skip(&name) {
            continue;
        }
        let file = open_entry_by_name(src, &name)?;
        writer
            .raw_copy_file(file)
            .map_err(|err| map_zip_error(&err, &name))?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum ChildKind {
    Dir,
    File { size: u64 },
}

fn list_entries<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    path: &VPath,
) -> Result<Vec<DirEntry>> {
    let prefix = ZipArchiveProvider::member_key(path);
    if !prefix.is_empty() {
        if file_exists(archive, &prefix) && !dir_exists(archive, &prefix) {
            return Err(VfsError::NotADirectory {
                path: path.display(),
            });
        }
        if !dir_exists(archive, &prefix) {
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
    for i in 0..archive.len() {
        let file = open_entry(archive, i)?;
        let name = file.name().to_owned();
        let rest = if prefix_slash.is_empty() {
            name.as_str()
        } else if let Some(r) = name.strip_prefix(&prefix_slash) {
            r
        } else {
            continue;
        };
        if rest.is_empty() {
            continue;
        }
        let Some((child, kind)) = child_from_rest(rest, file.is_dir(), file.size()) else {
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
                    object_identity: None,
                    file_type: FileType::Dir,
                    is_hidden: name.starts_with('.'),
                    size: 0,
                    mtime: None,
                },
                ChildKind::File { size } => Metadata {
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

/// Map a zip-relative remainder under the listed directory to one child name.
///
/// `photos/` → dir `photos`; `photos/a.jpg` → dir `photos`; `a.jpg` → file.
fn child_from_rest(rest: &str, entry_is_dir: bool, size: u64) -> Option<(&str, ChildKind)> {
    if let Some((first, rem)) = rest.split_once('/') {
        if first.is_empty() {
            return None;
        }
        let _ = rem;
        Some((first, ChildKind::Dir))
    } else if entry_is_dir {
        Some((rest.trim_end_matches('/'), ChildKind::Dir))
    } else {
        Some((rest, ChildKind::File { size }))
    }
}

fn lookup_metadata<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    path: &VPath,
    key: &str,
) -> Result<Metadata> {
    if dir_exists(archive, key) {
        return Ok(Metadata {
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
    match open_entry_by_name(archive, key) {
        Ok(file) => {
            if file.is_dir() {
                return Ok(Metadata {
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
            Ok(Metadata {
                object_identity: None,
                file_type: FileType::File,
                is_hidden: path
                    .segments()
                    .last()
                    .is_some_and(|n| n.display().starts_with('.')),
                size: file.size(),
                mtime: None,
            })
        }
        Err(VfsError::NotFound { .. }) => Err(VfsError::NotFound {
            path: path.display(),
        }),
        Err(err) => Err(err),
    }
}

fn open_entry<'a, R: Read + std::io::Seek>(
    archive: &'a mut ZipArchive<R>,
    index: usize,
) -> Result<zip::read::ZipFile<'a, R>> {
    // Listing/metadata must not demand a password; encrypted content is refused
    // only when the caller tries to read member bytes.
    archive
        .by_index_with_options(index, ZipReadOptions::new().ignore_encryption_flag(true))
        .map_err(|err| map_zip_error(&err, "/"))
}

fn open_entry_by_name<'a, R: Read + std::io::Seek>(
    archive: &'a mut ZipArchive<R>,
    name: &str,
) -> Result<zip::read::ZipFile<'a, R>> {
    let index = archive
        .index_for_name(name)
        .ok_or_else(|| VfsError::NotFound {
            path: format!("/{name}"),
        })?;
    open_entry(archive, index)
}

fn dir_exists<R: Read + std::io::Seek>(archive: &mut ZipArchive<R>, key: &str) -> bool {
    let dir_name = format!("{key}/");
    for i in 0..archive.len() {
        let Ok(file) = open_entry(archive, i) else {
            continue;
        };
        let name = file.name();
        if name == dir_name || name.starts_with(&dir_name) {
            return true;
        }
    }
    false
}

fn dir_has_children<R: Read + std::io::Seek>(archive: &mut ZipArchive<R>, key: &str) -> bool {
    let dir_name = format!("{key}/");
    for i in 0..archive.len() {
        let Ok(file) = open_entry(archive, i) else {
            continue;
        };
        let name = file.name();
        if name == dir_name {
            continue;
        }
        if name.starts_with(&dir_name) {
            return true;
        }
    }
    false
}

fn file_exists<R: Read + std::io::Seek>(archive: &mut ZipArchive<R>, key: &str) -> bool {
    match open_entry_by_name(archive, key) {
        Ok(file) => !file.is_dir(),
        Err(_) => false,
    }
}

fn map_zip_error(err: &ZipError, path: &str) -> VfsError {
    match err {
        ZipError::FileNotFound => VfsError::NotFound {
            path: path.to_owned(),
        },
        ZipError::UnsupportedArchive(msg) if *msg == ZipError::PASSWORD_REQUIRED => {
            VfsError::Unsupported { op: "read" }
        }
        ZipError::InvalidPassword => VfsError::Unsupported { op: "read" },
        ZipError::InvalidArchive(msg) => VfsError::InvalidInput {
            message: format!("invalid zip at {path}: {msg}"),
        },
        ZipError::Io(io_err) => VfsError::Io {
            message: format!("{path}: {io_err}"),
        },
        other => VfsError::Other {
            message: format!("{path}: {other}"),
        },
    }
}
