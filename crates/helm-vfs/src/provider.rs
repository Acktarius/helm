//! [`VfsProvider`] trait and supporting types (ARCHITECTURE §5.2).

use crate::error::{Result, VfsError};
use crate::vpath::VPath;

/// Return [`VfsError::Unsupported`] for an unimplemented operation.
///
/// Prefer this helper (or trait defaults) over `unimplemented!` / panic.
pub fn unsupported<T>(op: &'static str) -> Result<T> {
    Err(VfsError::Unsupported { op })
}

/// What a provider actually supports. Callers branch on this, not on type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub list: bool,
    pub metadata: bool,
    pub read: bool,
    pub write: bool,
    pub mkdir: bool,
    pub delete: bool,
    pub rename: bool,
    pub watch: bool,
}

/// Options for [`VfsProvider::list`]. Phase 0 leaves this empty.
#[derive(Debug, Clone, Default)]
pub struct ListOptions {}

/// Options for [`VfsProvider::write`]. Phase 0 leaves this empty.
#[derive(Debug, Clone, Default)]
pub struct WriteOptions {}

/// Delete semantics for [`VfsProvider::delete`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DeleteMode {
    /// Delete a single node (non-recursive).
    #[default]
    Single,
    /// Delete a directory tree recursively.
    Recursive,
}

/// Metadata for a VFS node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    pub is_dir: bool,
    pub size: u64,
    /// Unix epoch seconds; `None` when unknown.
    pub mtime: Option<i64>,
}

/// One entry yielded by a directory listing stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    pub name: String,
    pub metadata: Metadata,
}

/// Streaming directory listing.
///
/// Phase 0 backs this with an in-memory iterator. True async streaming lands later.
pub struct ListingStream {
    inner: Box<dyn Iterator<Item = Result<DirEntry>> + Send>,
}

impl std::fmt::Debug for ListingStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListingStream").finish_non_exhaustive()
    }
}

impl ListingStream {
    /// Build a stream from an already-materialized entry list.
    pub fn from_entries(entries: Vec<DirEntry>) -> Self {
        Self {
            inner: Box::new(entries.into_iter().map(Ok)),
        }
    }

    /// Build a stream from precomputed fallible results.
    pub fn from_results(results: Vec<Result<DirEntry>>) -> Self {
        Self {
            inner: Box::new(results.into_iter()),
        }
    }
}

impl Iterator for ListingStream {
    type Item = Result<DirEntry>;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}

/// Opaque async read handle (Phase-0 stub; real `AsyncRead` wiring later).
#[derive(Debug)]
pub struct AsyncReadHandle {
    _private: (),
}

/// Opaque async write handle (Phase-0 stub; real `AsyncWrite` wiring later).
#[derive(Debug)]
pub struct AsyncWriteHandle {
    _private: (),
}

/// A single filesystem watch notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchEvent {
    pub path: VPath,
    pub kind: WatchEventKind,
}

/// Kind of change reported by [`WatchStream`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchEventKind {
    Created,
    Modified,
    Deleted,
    /// Provider lost the watch; callers should re-subscribe.
    Rescan,
}

/// Streaming watch notifications.
///
/// Phase 0 backs this with an in-memory iterator (usually empty / unused).
pub struct WatchStream {
    inner: Box<dyn Iterator<Item = Result<WatchEvent>> + Send>,
}

impl std::fmt::Debug for WatchStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WatchStream").finish_non_exhaustive()
    }
}

impl WatchStream {
    /// Empty watch stream (useful for unsupported / no-op providers).
    pub fn empty() -> Self {
        Self {
            inner: Box::new(std::iter::empty()),
        }
    }

    /// Build a stream from precomputed events.
    pub fn from_events(events: Vec<WatchEvent>) -> Self {
        Self {
            inner: Box::new(events.into_iter().map(Ok)),
        }
    }
}

impl Iterator for WatchStream {
    type Item = Result<WatchEvent>;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }
}

/// Central VFS abstraction (ARCHITECTURE §5.2).
///
/// Required methods: [`list`](Self::list), [`metadata`](Self::metadata),
/// [`capabilities`](Self::capabilities).
/// Optional methods default to [`VfsError::Unsupported`] — never panic.
pub trait VfsProvider {
    /// List directory entries at `path` as a stream.
    fn list(&self, path: &VPath, opts: ListOptions) -> Result<ListingStream> {
        let _ = (path, opts);
        unsupported("list")
    }

    /// Read metadata for a single node.
    fn metadata(&self, path: &VPath) -> Result<Metadata> {
        let _ = path;
        unsupported("metadata")
    }

    /// Open `path` for reading.
    fn read(&self, path: &VPath) -> Result<AsyncReadHandle> {
        let _ = path;
        unsupported("read")
    }

    /// Open `path` for writing.
    fn write(&self, path: &VPath, opts: WriteOptions) -> Result<AsyncWriteHandle> {
        let _ = (path, opts);
        unsupported("write")
    }

    /// Create a directory at `path`.
    fn mkdir(&self, path: &VPath) -> Result<()> {
        let _ = path;
        unsupported("mkdir")
    }

    /// Delete `path` according to `mode`.
    fn delete(&self, path: &VPath, mode: DeleteMode) -> Result<()> {
        let _ = (path, mode);
        unsupported("delete")
    }

    /// Rename / move `from` to `to`.
    fn rename(&self, from: &VPath, to: &VPath) -> Result<()> {
        let _ = (from, to);
        unsupported("rename")
    }

    /// Watch `path` for changes (optional capability).
    fn watch(&self, path: &VPath) -> Result<WatchStream> {
        let _ = path;
        unsupported("watch")
    }

    /// Declare which operations this provider supports.
    fn capabilities(&self) -> Capabilities;
}
