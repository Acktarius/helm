//! [`VfsProvider`] trait and supporting types (ARCHITECTURE §5.2).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;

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

/// What a symlink's target resolves to, when known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    File,
    Dir,
}

/// The kind of node a [`Metadata`] / [`DirEntry`] represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileType {
    File,
    Dir,
    /// `target: None` represents a broken link (target missing or unresolved).
    Symlink {
        target: Option<TargetKind>,
    },
}

/// Metadata for a VFS node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    pub file_type: FileType,
    pub is_hidden: bool,
    pub size: u64,
    /// Unix epoch seconds; `None` when unknown.
    pub mtime: Option<i64>,
}

impl Metadata {
    /// True only for [`FileType::Dir`]. A symlink pointing at a directory is
    /// deliberately NOT `is_dir()` — callers that care about symlink-to-dir
    /// must match on `file_type` explicitly.
    pub fn is_dir(&self) -> bool {
        matches!(self.file_type, FileType::Dir)
    }

    /// True for any [`FileType::Symlink`], resolved or broken.
    pub fn is_symlink(&self) -> bool {
        matches!(self.file_type, FileType::Symlink { .. })
    }
}

/// One entry yielded by a directory listing stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    pub name: crate::name::VfsName,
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

    /// Build a stream from a lazy iterator, without materializing it first.
    ///
    /// Prefer this over [`Self::from_entries`]/[`Self::from_results`] when
    /// entries come from an inherently lazy source (e.g. `std::fs::ReadDir`)
    /// that a provider wants to stream incrementally rather than collect
    /// upfront.
    ///
    /// This is an inherent constructor, not `std::iter::FromIterator` — the
    /// item type is already `Result<DirEntry>` (no fallible-collect wrapper
    /// needed) and it carries an extra `Send + 'static` bound that
    /// `FromIterator::from_iter` can't express.
    #[allow(clippy::should_implement_trait)]
    pub fn from_iter<I>(iter: I) -> Self
    where
        I: Iterator<Item = Result<DirEntry>> + Send + 'static,
    {
        Self {
            inner: Box::new(iter),
        }
    }
}

impl Iterator for ListingStream {
    type Item = Result<DirEntry>;

    fn next(&mut self) -> Option<Self::Item> {
        self.inner.next()
    }

    /// Forwarded from the wrapped iterator rather than left at `Iterator`'s
    /// default `(0, None)`.
    ///
    /// Without this, EVERY stream — including the `Vec`-backed ones from
    /// [`Self::from_entries`]/[`Self::from_results`], which know their exact
    /// remaining count — claimed to know nothing about what was left, so a
    /// consumer sizing work off the lower bound (e.g. reserving capacity)
    /// silently got the pessimal answer. Note this is a correctness fix for
    /// consumers that only OPTIMIZE on `size_hint`; it can never become a
    /// batching *strategy*, because a genuinely lazy source (`std::fs::ReadDir`
    /// behind [`Self::from_iter`]) still legitimately reports `(0, None)`.
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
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

/// Outcome of a non-blocking [`WatchStream::try_recv`].
pub enum TryRecvResult {
    /// An event (or a provider-reported error) was ready.
    Event(Result<WatchEvent>),
    /// No event is currently pending; the stream remains usable — call
    /// `try_recv`/`recv` again later.
    Empty,
    /// The stream has terminated: the paired [`WatchGuard`] was dropped (or
    /// the producer went away). No more events will ever arrive.
    Terminated,
}

impl std::fmt::Debug for TryRecvResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Event(event) => f.debug_tuple("Event").field(event).finish(),
            Self::Empty => write!(f, "Empty"),
            Self::Terminated => write!(f, "Terminated"),
        }
    }
}

/// Producer handle used to emit [`WatchEvent`]s into a paired [`WatchStream`].
///
/// Cloneable: hand copies to however many producer tasks/threads need to
/// feed the same stream. Sending after the paired stream (and its
/// [`WatchGuard`]) is gone is a silent no-op — nobody is left to observe it.
#[derive(Clone)]
pub struct WatchSender {
    tx: Sender<Result<WatchEvent>>,
}

impl std::fmt::Debug for WatchSender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WatchSender").finish_non_exhaustive()
    }
}

impl WatchSender {
    /// Emit one event (or provider error) into the paired stream.
    pub fn send(&self, event: Result<WatchEvent>) {
        // A closed receiver just means nobody is watching anymore; dropping
        // the event is the correct behavior (no panics on teardown races).
        let _ = self.tx.send(event);
    }
}

/// Cancellation guard paired 1:1 with a [`WatchStream`].
///
/// Dropping the guard terminates the stream: subsequent `recv` calls return
/// `None` and `try_recv` calls return [`TryRecvResult::Terminated`], even if
/// [`WatchSender`] handles are still alive elsewhere. Providers may attach a
/// cleanup action (e.g. tearing down a `notify` watcher/thread) that runs
/// exactly once, when the guard is dropped.
pub struct WatchGuard {
    terminated: Arc<AtomicBool>,
    cleanup: Option<Box<dyn FnOnce() + Send>>,
}

impl std::fmt::Debug for WatchGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WatchGuard").finish_non_exhaustive()
    }
}

impl WatchGuard {
    /// Attach (or replace) the cleanup action run once, when this guard is
    /// dropped. Intended for provider-owned teardown, e.g. dropping a
    /// `notify` watcher so it stops emitting into the channel.
    pub fn set_cleanup(&mut self, cleanup: impl FnOnce() + Send + 'static) {
        self.cleanup = Some(Box::new(cleanup));
    }
}

impl Drop for WatchGuard {
    fn drop(&mut self) {
        // Signal termination first: the stream must observe it regardless
        // of whether cleanup runs synchronously or panics.
        self.terminated.store(true, Ordering::Release);
        if let Some(cleanup) = self.cleanup.take() {
            cleanup();
        }
    }
}

/// Streaming watch notifications, backed by an internal channel.
///
/// Providers MUST NOT debounce events — that is the engine's responsibility
/// (a later phase). This type only carries whatever the provider emits.
pub struct WatchStream {
    rx: Receiver<Result<WatchEvent>>,
    terminated: Arc<AtomicBool>,
    /// Optional guard folded into the stream's own lifetime (see
    /// [`Self::with_guard`]). Never read, only held: its `Drop` impl is the
    /// entire point.
    _guard: Option<WatchGuard>,
}

impl std::fmt::Debug for WatchStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WatchStream").finish_non_exhaustive()
    }
}

impl WatchStream {
    /// Build a channel-backed stream paired with a producer handle
    /// ([`WatchSender`]) and a cancellation guard ([`WatchGuard`]).
    pub fn channel() -> (Self, WatchSender, WatchGuard) {
        let (tx, rx) = mpsc::channel();
        let terminated = Arc::new(AtomicBool::new(false));
        let stream = Self {
            rx,
            terminated: Arc::clone(&terminated),
            _guard: None,
        };
        let sender = WatchSender { tx };
        let guard = WatchGuard {
            terminated,
            cleanup: None,
        };
        (stream, sender, guard)
    }

    /// Fold a [`WatchGuard`] into this stream so dropping the stream also
    /// drops the guard — running its cleanup and marking the stream
    /// terminated — even though [`VfsProvider::watch`] only returns a bare
    /// `WatchStream` with no separate guard slot.
    ///
    /// Providers whose backing resource (e.g. a `notify` watcher) must be
    /// torn down when the caller is done with the stream use this to attach
    /// that teardown to the stream's own `Drop`, since callers only ever see
    /// the `WatchStream` value from the trait method.
    pub fn with_guard(mut self, guard: WatchGuard) -> Self {
        self._guard = Some(guard);
        self
    }

    /// Empty watch stream (useful for unsupported / no-op providers).
    ///
    /// Terminates immediately: its sender and guard are dropped on the spot.
    pub fn empty() -> Self {
        let (stream, _sender, _guard) = Self::channel();
        stream
    }

    /// Build a stream already populated with precomputed events.
    ///
    /// All events are enqueued up front, then the sender/guard are dropped —
    /// the stream yields every event in order and terminates after the last.
    pub fn from_events(events: Vec<WatchEvent>) -> Self {
        let (stream, sender, _guard) = Self::channel();
        for event in events {
            sender.send(Ok(event));
        }
        stream
    }

    /// Blocking receive: the next event, or `None` once the stream has
    /// terminated (guard dropped / producer gone).
    ///
    /// Buffered events are always delivered first, in order; termination is
    /// only observed once the buffer is drained, so it never discards
    /// already-sent events.
    pub fn recv(&self) -> Option<Result<WatchEvent>> {
        match self.rx.try_recv() {
            Ok(event) => return Some(event),
            Err(TryRecvError::Disconnected) => return None,
            Err(TryRecvError::Empty) => {}
        }
        if self.terminated.load(Ordering::Acquire) {
            return None;
        }
        self.rx.recv().ok()
    }

    /// Non-blocking receive: never blocks, even while the stream is alive
    /// and no event is pending.
    pub fn try_recv(&self) -> TryRecvResult {
        match self.rx.try_recv() {
            Ok(event) => TryRecvResult::Event(event),
            Err(TryRecvError::Disconnected) => TryRecvResult::Terminated,
            Err(TryRecvError::Empty) => {
                if self.terminated.load(Ordering::Acquire) {
                    TryRecvResult::Terminated
                } else {
                    TryRecvResult::Empty
                }
            }
        }
    }
}

impl Iterator for WatchStream {
    type Item = Result<WatchEvent>;

    fn next(&mut self) -> Option<Self::Item> {
        self.recv()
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

#[cfg(test)]
mod listing_stream_tests {
    use super::*;
    use crate::name::VfsName;

    fn entry(name: &str) -> DirEntry {
        DirEntry {
            name: VfsName::from(name),
            metadata: Metadata {
                file_type: FileType::File,
                is_hidden: false,
                size: 0,
                mtime: None,
            },
        }
    }

    /// Task 7.1: a materialized stream must report the count it actually
    /// knows, not `Iterator`'s pessimal default.
    #[test]
    fn from_entries_forwards_the_backing_iterator_size_hint() {
        let mut stream = ListingStream::from_entries(vec![entry("a"), entry("b"), entry("c")]);
        assert_eq!(stream.size_hint(), (3, Some(3)));
        let _ = stream.next();
        assert_eq!(stream.size_hint(), (2, Some(2)));
    }

    #[test]
    fn from_results_forwards_the_backing_iterator_size_hint() {
        let stream = ListingStream::from_results(vec![Ok(entry("a")), Ok(entry("b"))]);
        assert_eq!(stream.size_hint(), (2, Some(2)));
    }

    /// The other half of the same fix: a genuinely lazy source STILL reports
    /// no lower bound, which is why nothing downstream may treat
    /// `size_hint().0 > 0` as "more entries are ready".
    #[test]
    fn from_iter_over_a_source_without_a_hint_still_reports_no_lower_bound() {
        struct NoHint;
        impl Iterator for NoHint {
            type Item = Result<DirEntry>;
            fn next(&mut self) -> Option<Self::Item> {
                None
            }
            fn size_hint(&self) -> (usize, Option<usize>) {
                (0, None)
            }
        }

        let stream = ListingStream::from_iter(NoHint);
        assert_eq!(stream.size_hint(), (0, None));
    }
}

#[cfg(test)]
mod watch_tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    fn event(path: &str, kind: WatchEventKind) -> WatchEvent {
        WatchEvent {
            path: VPath::parse(path).expect("valid path"),
            kind,
        }
    }

    #[test]
    fn recv_delivers_events_in_order() {
        let stream = WatchStream::from_events(vec![
            event("/a", WatchEventKind::Created),
            event("/b", WatchEventKind::Modified),
        ]);

        assert_eq!(
            stream.recv().expect("event").expect("ok"),
            event("/a", WatchEventKind::Created)
        );
        assert_eq!(
            stream.recv().expect("event").expect("ok"),
            event("/b", WatchEventKind::Modified)
        );
        assert!(stream.recv().is_none());
    }

    #[test]
    fn try_recv_on_empty_stream_does_not_block_and_stream_stays_usable() {
        let (stream, sender, _guard) = WatchStream::channel();

        assert!(matches!(stream.try_recv(), TryRecvResult::Empty));

        sender.send(Ok(event("/a", WatchEventKind::Created)));
        match stream.try_recv() {
            TryRecvResult::Event(Ok(ev)) => assert_eq!(ev, event("/a", WatchEventKind::Created)),
            other => panic!("expected Event(Ok(_)), got {other:?}"),
        }

        // Stream remains usable: still reports Empty, not Terminated.
        assert!(matches!(stream.try_recv(), TryRecvResult::Empty));
    }

    #[test]
    fn guard_drop_terminates_stream() {
        let (stream, sender, guard) = WatchStream::channel();
        // Keep `sender` alive: proves termination comes from the guard
        // itself, not from the mpsc sender refcount hitting zero.
        drop(guard);

        assert!(stream.recv().is_none());
        assert!(matches!(stream.try_recv(), TryRecvResult::Terminated));
        drop(sender);
    }

    #[test]
    fn cleanup_closure_runs_on_guard_drop() {
        let ran = Arc::new(AtomicBool::new(false));
        let ran_clone = Arc::clone(&ran);
        let (_stream, _sender, mut guard) = WatchStream::channel();
        guard.set_cleanup(move || ran_clone.store(true, Ordering::SeqCst));

        assert!(!ran.load(Ordering::SeqCst));
        drop(guard);
        assert!(ran.load(Ordering::SeqCst));
    }

    #[test]
    fn empty_stream_terminates_immediately() {
        let stream = WatchStream::empty();
        assert!(stream.recv().is_none());
        assert!(matches!(stream.try_recv(), TryRecvResult::Terminated));
    }

    #[test]
    fn from_events_still_works_as_iterator() {
        let events = vec![
            event("/a", WatchEventKind::Created),
            event("/b", WatchEventKind::Deleted),
        ];
        let stream = WatchStream::from_events(events.clone());
        let collected: Vec<_> = stream.map(|r| r.expect("ok")).collect();
        assert_eq!(collected, events);
    }
}

#[cfg(test)]
mod metadata_tests {
    use super::*;
    use crate::name::VfsName;

    fn meta(file_type: FileType, is_hidden: bool) -> Metadata {
        Metadata {
            file_type,
            is_hidden,
            size: 0,
            mtime: None,
        }
    }

    #[test]
    fn is_dir_true_only_for_dir_variant() {
        assert!(meta(FileType::Dir, false).is_dir());
        assert!(!meta(FileType::File, false).is_dir());
        // Symlink-to-dir is deliberately NOT is_dir(); callers must inspect
        // `file_type` explicitly to detect that case.
        assert!(!meta(
            FileType::Symlink {
                target: Some(TargetKind::Dir)
            },
            false
        )
        .is_dir());
    }

    #[test]
    fn is_symlink_true_only_for_symlink_variant() {
        assert!(meta(FileType::Symlink { target: None }, false).is_symlink());
        assert!(meta(
            FileType::Symlink {
                target: Some(TargetKind::File)
            },
            false
        )
        .is_symlink());
        assert!(!meta(FileType::File, false).is_symlink());
        assert!(!meta(FileType::Dir, false).is_symlink());
    }

    #[test]
    fn broken_symlink_has_no_target_kind() {
        let file_type = FileType::Symlink { target: None };
        match file_type {
            FileType::Symlink { target } => assert_eq!(target, None),
            other => panic!("expected Symlink, got {other:?}"),
        }
    }

    #[test]
    fn symlink_target_kind_distinguishes_file_and_dir() {
        let to_file = FileType::Symlink {
            target: Some(TargetKind::File),
        };
        let to_dir = FileType::Symlink {
            target: Some(TargetKind::Dir),
        };
        assert_ne!(to_file, to_dir);
    }

    #[test]
    fn metadata_carries_is_hidden_flag() {
        assert!(meta(FileType::File, true).is_hidden);
        assert!(!meta(FileType::File, false).is_hidden);
    }

    #[test]
    fn dir_entry_name_is_vfs_name() {
        let entry = DirEntry {
            name: VfsName::from("readme.txt"),
            metadata: meta(FileType::File, false),
        };
        assert_eq!(entry.name.display(), "readme.txt");
        assert_eq!(entry.name, VfsName::from("readme.txt"));
    }
}
