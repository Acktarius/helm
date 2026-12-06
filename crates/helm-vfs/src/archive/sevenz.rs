//! 7z-backed read-only [`VfsProvider`].

use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::Arc;

use sevenz_rust::{Password, SevenZReader};

use crate::error::{Result, VfsError};
use crate::name::VfsName;
use crate::provider::{
    unsupported, Capabilities, DeleteMode, DirEntry, FileType, ListOptions, ListingStream,
    Metadata, ReadHandle, ReadSource, RenameOptions, VfsProvider, WatchStream, WriteHandle,
    WriteOptions,
};
use crate::vpath::VPath;

/// Shared state for [`SevenZArchiveProvider`].
struct SevenZInner {
    parent: Arc<dyn VfsProvider + Send + Sync>,
    archive_path: VPath,
}

/// One indexed member (directory or file) from the 7z central directory.
#[derive(Clone)]
struct SevenZMember {
    /// Archive-relative path without a trailing slash.
    key: String,
    is_dir: bool,
    size: u64,
}

/// Read-only archive provider over a 7z file living on a parent [`VfsProvider`].
///
/// Relative paths are 7z member paths (`/` is the archive root). Mutations
/// always return [`VfsError::Unsupported`]. `watch` is false.
pub struct SevenZArchiveProvider {
    inner: Arc<SevenZInner>,
}

impl SevenZArchiveProvider {
    /// Open a 7z file at `archive_path` on `parent`.
    ///
    /// Does not parse the archive eagerly — listing/reading validate contents.
    pub fn new(parent: Arc<dyn VfsProvider + Send + Sync>, archive_path: VPath) -> Self {
        Self {
            inner: Arc::new(SevenZInner {
                parent,
                archive_path,
            }),
        }
    }

    /// Absolute path of the archive file on the parent provider.
    pub fn archive_path(&self) -> &VPath {
        &self.inner.archive_path
    }

    fn load_bytes(inner: &SevenZInner) -> Result<Vec<u8>> {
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

    fn open_reader(bytes: Vec<u8>) -> Result<SevenZReader<Cursor<Vec<u8>>>> {
        let len = bytes.len() as u64;
        SevenZReader::new(Cursor::new(bytes), len, Password::empty()).map_err(map_sevenz_error)
    }

    fn load_members(inner: &SevenZInner) -> Result<Vec<SevenZMember>> {
        let bytes = Self::load_bytes(inner)?;
        let reader = Self::open_reader(bytes)?;
        Ok(index_members(reader.archive().files.iter()))
    }

    fn member_key(path: &VPath) -> String {
        path.segments()
            .iter()
            .map(VfsName::display)
            .collect::<Vec<_>>()
            .join("/")
    }

    fn read_member_bytes(inner: &SevenZInner, key: &str) -> Result<Vec<u8>> {
        let bytes = Self::load_bytes(inner)?;
        let mut reader = Self::open_reader(bytes)?;
        let mut found: Option<Vec<u8>> = None;
        reader
            .for_each_entries(|entry, reader| {
                if entry.is_directory() {
                    return Ok(true);
                }
                let name = normalize_member_name(entry.name());
                if name != key {
                    // Solid archives require consuming preceding streams.
                    let mut sink = std::io::sink();
                    std::io::copy(reader, &mut sink).map_err(sevenz_rust::Error::io)?;
                    return Ok(true);
                }
                let mut data = Vec::new();
                std::io::copy(reader, &mut data).map_err(sevenz_rust::Error::io)?;
                found = Some(data);
                Ok(false)
            })
            .map_err(map_sevenz_error)?;
        found.ok_or_else(|| VfsError::NotFound {
            path: format!("/{key}"),
        })
    }
}

impl VfsProvider for SevenZArchiveProvider {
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
            write: false,
            mkdir: false,
            delete: false,
            rename: false,
            watch: false,
            atomic_publish: false,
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
        if !file_exists(&members, &key) {
            return Err(VfsError::NotFound {
                path: path.display(),
            });
        }
        let data = Self::read_member_bytes(&self.inner, &key)?;
        Ok(ReadHandle::new(Box::new(BytesSource {
            bytes: data,
            pos: 0,
        })))
    }

    fn write(&self, _path: &VPath, _opts: WriteOptions) -> Result<WriteHandle> {
        unsupported("write")
    }

    fn mkdir(&self, _path: &VPath) -> Result<()> {
        unsupported("mkdir")
    }

    fn delete(&self, _path: &VPath, _mode: DeleteMode) -> Result<()> {
        unsupported("delete")
    }

    fn rename(&self, _from: &VPath, _to: &VPath, _opts: RenameOptions) -> Result<()> {
        unsupported("rename")
    }

    fn watch(&self, _path: &VPath) -> Result<WatchStream> {
        unsupported("watch")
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

fn normalize_member_name(name: &str) -> String {
    name.trim_matches('/').replace('\\', "/")
}

fn index_members<'a>(
    files: impl Iterator<Item = &'a sevenz_rust::SevenZArchiveEntry>,
) -> Vec<SevenZMember> {
    let mut members = Vec::new();
    let mut seen_dirs: BTreeMap<String, ()> = BTreeMap::new();
    for entry in files {
        let key = normalize_member_name(entry.name());
        if key.is_empty() {
            continue;
        }
        // Synthesize parent directories so nested members list correctly.
        let mut prefix = String::new();
        let parts: Vec<&str> = key.split('/').collect();
        for (i, part) in parts.iter().enumerate() {
            if part.is_empty() {
                continue;
            }
            if i + 1 < parts.len() {
                if !prefix.is_empty() {
                    prefix.push('/');
                }
                prefix.push_str(part);
                seen_dirs.insert(prefix.clone(), ());
            }
        }
        members.push(SevenZMember {
            key,
            is_dir: entry.is_directory(),
            size: entry.size(),
        });
    }
    for dir in seen_dirs.into_keys() {
        if !members.iter().any(|m| m.key == dir) {
            members.push(SevenZMember {
                key: dir,
                is_dir: true,
                size: 0,
            });
        }
    }
    members
}

#[derive(Clone, Copy)]
enum ChildKind {
    Dir,
    File { size: u64 },
}

fn list_entries(members: &[SevenZMember], path: &VPath) -> Result<Vec<DirEntry>> {
    let prefix = SevenZArchiveProvider::member_key(path);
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
        let Some((child, kind)) = child_from_rest(rest, member.is_dir, member.size) else {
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
        Some((rest.trim_end_matches('/'), ChildKind::Dir))
    } else {
        Some((rest, ChildKind::File { size }))
    }
}

fn lookup_metadata(members: &[SevenZMember], path: &VPath, key: &str) -> Result<Metadata> {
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
            size: member.size,
            mtime: None,
        });
    }
    Err(VfsError::NotFound {
        path: path.display(),
    })
}

fn file_exists(members: &[SevenZMember], key: &str) -> bool {
    members.iter().any(|m| m.key == key && !m.is_dir)
}

fn dir_exists(members: &[SevenZMember], key: &str) -> bool {
    if members.iter().any(|m| m.key == key && m.is_dir) {
        return true;
    }
    let prefix = format!("{key}/");
    members.iter().any(|m| m.key.starts_with(&prefix))
}

fn map_sevenz_error(err: sevenz_rust::Error) -> VfsError {
    match err {
        sevenz_rust::Error::PasswordRequired
        | sevenz_rust::Error::MaybeBadPassword(_)
        | sevenz_rust::Error::UnsupportedCompressionMethod(_)
        | sevenz_rust::Error::Unsupported(_)
        | sevenz_rust::Error::ExternalUnsupported => VfsError::Unsupported { op: "sevenz" },
        other => VfsError::InvalidInput {
            message: other.to_string(),
        },
    }
}
