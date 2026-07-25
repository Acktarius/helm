//! In-memory [`FakeVfs`] for deterministic VFS tests.
//!
//! # TOML fixture schema
//!
//! Path-keyed entries under `[entry."<path>"]`:
//!
//! ```toml
//! [entry."/"]
//! kind = "dir"
//!
//! [entry."/docs"]
//! kind = "dir"
//!
//! [entry."/docs/readme.txt"]
//! kind = "file"
//! size = 12
//! hidden = true
//! ```
//!
//! - `kind` is `"dir"` or `"file"` (required).
//! - `size` is required for files (bytes); ignored for directories (treated as 0).
//! - `hidden` is optional, defaults to `false`.
//! - Parent directories should be declared; `/` is ensured automatically.
//! - TOML is UTF-8 by definition, so fixture names loaded via [`FakeVfs::from_toml`]
//!   are always UTF-8. For non-UTF-8 entry names (any host OS), use the
//!   `*_named` builder methods (e.g. [`FakeVfsBuilder::file_named`]) instead.
//!
//! Load with [`FakeVfs::from_toml`].

use std::collections::BTreeMap;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use helm_vfs::{
    Capabilities, DirEntry, FileType, ListOptions, ListingStream, Metadata, Result as VfsResult,
    VPath, VfsError, VfsName, VfsProvider, WatchEvent, WatchGuard, WatchSender, WatchStream,
};
use serde::Deserialize;
use thiserror::Error;

/// Fault injected into a [`FakeVfs`] operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// Cause matching operations on the path to return this typed error.
    Error(VfsError),
}

/// Errors from constructing a [`FakeVfs`] (builder / TOML).
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FakeVfsError {
    #[error("invalid path: {0}")]
    InvalidPath(String),
    #[error("fixture parse error: {0}")]
    Parse(String),
    #[error("{0}")]
    Other(String),
}

#[derive(Debug, Clone)]
struct Node {
    is_dir: bool,
    size: u64,
    is_hidden: bool,
}

fn node_file_type(is_dir: bool) -> FileType {
    if is_dir {
        FileType::Dir
    } else {
        FileType::File
    }
}

/// Lock a [`Mutex`], recovering the inner value even if a prior panic
/// poisoned it (test-harness state must stay usable across assertion
/// failures within the same test process).
fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Split an absolute path string into [`VfsName`] segments.
///
/// Falls back to treating the whole string as a single segment if it does
/// not parse as an absolute [`VPath`] (defensive — never panics).
fn parse_segments(path: &str) -> Vec<VfsName> {
    match VPath::parse(path) {
        Ok(p) => p.segments().to_vec(),
        Err(_) => vec![VfsName::from(path)],
    }
}

/// Segments for a child entry named `name` under the directory `parent`.
///
/// `parent` stays a UTF-8 path string; `name` may be any [`VfsName`],
/// including non-UTF-8 ones on any host OS.
fn child_segments(parent: &str, name: VfsName) -> Vec<VfsName> {
    let mut segments = parse_segments(parent);
    segments.push(name);
    segments
}

/// Declarative builder for an in-memory fake filesystem tree.
#[derive(Debug)]
pub struct FakeVfsBuilder {
    nodes: BTreeMap<Vec<VfsName>, Node>,
}

impl Default for FakeVfsBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeVfsBuilder {
    pub fn new() -> Self {
        let mut nodes = BTreeMap::new();
        nodes.insert(
            Vec::new(),
            Node {
                is_dir: true,
                size: 0,
                is_hidden: false,
            },
        );
        Self { nodes }
    }

    /// Declare a directory at an absolute path.
    pub fn dir(self, path: &str) -> Self {
        self.insert(
            parse_segments(path),
            Node {
                is_dir: true,
                size: 0,
                is_hidden: false,
            },
        )
    }

    /// Declare a hidden directory at an absolute path.
    pub fn hidden_dir(self, path: &str) -> Self {
        self.insert(
            parse_segments(path),
            Node {
                is_dir: true,
                size: 0,
                is_hidden: true,
            },
        )
    }

    /// Declare a file at an absolute path with the given size in bytes.
    pub fn file(self, path: &str, size: u64) -> Self {
        self.insert(
            parse_segments(path),
            Node {
                is_dir: false,
                size,
                is_hidden: false,
            },
        )
    }

    /// Declare a hidden file at an absolute path with the given size in bytes.
    pub fn hidden_file(self, path: &str, size: u64) -> Self {
        self.insert(
            parse_segments(path),
            Node {
                is_dir: false,
                size,
                is_hidden: true,
            },
        )
    }

    /// Declare a directory named `name` under `parent`.
    ///
    /// `parent` is a UTF-8 absolute path string (as with [`Self::dir`]); `name`
    /// accepts anything convertible to [`VfsName`] — including a non-UTF-8
    /// `OsString`/`OsStr` built via platform-specific constructors — so fixtures
    /// can exercise exact non-UTF-8 round-trip through [`VfsProvider::list`] on
    /// any host OS. TOML fixtures cannot express this (TOML is UTF-8 by
    /// definition); use this builder method instead.
    pub fn dir_named(self, parent: &str, name: impl Into<VfsName>) -> Self {
        self.insert(
            child_segments(parent, name.into()),
            Node {
                is_dir: true,
                size: 0,
                is_hidden: false,
            },
        )
    }

    /// Hidden-directory counterpart of [`Self::dir_named`].
    pub fn hidden_dir_named(self, parent: &str, name: impl Into<VfsName>) -> Self {
        self.insert(
            child_segments(parent, name.into()),
            Node {
                is_dir: true,
                size: 0,
                is_hidden: true,
            },
        )
    }

    /// File counterpart of [`Self::dir_named`] — see its docs for non-UTF-8 support.
    pub fn file_named(self, parent: &str, name: impl Into<VfsName>, size: u64) -> Self {
        self.insert(
            child_segments(parent, name.into()),
            Node {
                is_dir: false,
                size,
                is_hidden: false,
            },
        )
    }

    /// Hidden-file counterpart of [`Self::file_named`].
    pub fn hidden_file_named(self, parent: &str, name: impl Into<VfsName>, size: u64) -> Self {
        self.insert(
            child_segments(parent, name.into()),
            Node {
                is_dir: false,
                size,
                is_hidden: true,
            },
        )
    }

    fn insert(mut self, key: Vec<VfsName>, node: Node) -> Self {
        self.nodes.insert(key, node);
        self
    }

    pub fn build(self) -> FakeVfs {
        FakeVfs {
            nodes: self.nodes,
            faults: HashMap::new(),
            scripts: Mutex::new(HashMap::new()),
        }
    }
}

/// A scripted feed of [`WatchEvent`]s (or errors) for one watched path.
///
/// Obtained via [`FakeVfs::watch_script`]; every [`VfsProvider::watch`] call
/// on the same path shares the same script and gets its own [`WatchStream`]
/// fed from it. Semantics:
///
/// - Each `watch()` call replays every previously-`emit`ted item (in order)
///   into its new stream, then keeps delivering future `emit`/`emit_error`
///   calls live — so scripting before or after `watch()` both work.
/// - `close()` terminates every stream — past and future — subscribed to
///   this script; already-enqueued items are still delivered first (they sit
///   in each stream's channel buffer), matching [`WatchGuard`] drop semantics.
/// - Cloneable and `Send`: hand a clone to another thread to drive events
///   from there (e.g. a debounce test feeding a background engine).
#[derive(Clone)]
pub struct WatchScript {
    state: Arc<Mutex<ScriptState>>,
}

#[derive(Default)]
struct ScriptState {
    log: Vec<VfsResult<WatchEvent>>,
    closed: bool,
    subscribers: Vec<(WatchSender, WatchGuard)>,
}

impl std::fmt::Debug for WatchScript {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WatchScript").finish_non_exhaustive()
    }
}

impl WatchScript {
    fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(ScriptState::default())),
        }
    }

    /// Enqueue a successful watch event, delivered (in order) to every
    /// stream already subscribed and to any subscribed later. No-op once
    /// [`Self::close`] has been called.
    pub fn emit(&self, event: WatchEvent) {
        self.push(Ok(event));
    }

    /// Enqueue a provider error, delivered like [`Self::emit`]. No-op once
    /// [`Self::close`] has been called.
    pub fn emit_error(&self, err: VfsError) {
        self.push(Err(err));
    }

    /// Terminate every stream subscribed to this script, now and in the
    /// future. Idempotent; already-enqueued items are still delivered before
    /// termination is observed by each stream.
    pub fn close(&self) {
        let mut state = lock_or_recover(&self.state);
        state.closed = true;
        // Dropping each (sender, guard) pair terminates its stream via the
        // same guard-drop path a real WatchStream consumer would observe.
        state.subscribers.clear();
    }

    fn push(&self, item: VfsResult<WatchEvent>) {
        let mut state = lock_or_recover(&self.state);
        if state.closed {
            return;
        }
        for (sender, _guard) in &state.subscribers {
            sender.send(item.clone());
        }
        state.log.push(item);
    }

    /// Build a fresh [`WatchStream`] fed by this script: past events replay
    /// first, then live events arrive as they're emitted.
    fn subscribe(&self) -> WatchStream {
        let (stream, sender, guard) = WatchStream::channel();
        let mut state = lock_or_recover(&self.state);
        for item in &state.log {
            sender.send(item.clone());
        }
        if !state.closed {
            state.subscribers.push((sender, guard));
        }
        // If already closed, `guard` drops here at end of scope, terminating
        // the stream immediately after the replayed events are delivered.
        stream
    }
}

/// Deterministic in-memory [`VfsProvider`] for tests.
#[derive(Debug)]
pub struct FakeVfs {
    nodes: BTreeMap<Vec<VfsName>, Node>,
    /// Injected faults keyed by canonical path display.
    faults: HashMap<String, Fault>,
    /// Scripted watch feeds, keyed by watched path segments.
    scripts: Mutex<HashMap<Vec<VfsName>, WatchScript>>,
}

impl Default for FakeVfs {
    fn default() -> Self {
        Self::empty()
    }
}

impl FakeVfs {
    pub fn empty() -> Self {
        FakeVfsBuilder::new().build()
    }

    pub fn builder() -> FakeVfsBuilder {
        FakeVfsBuilder::new()
    }

    /// Load a tree from the TOML fixture schema documented at the module level.
    pub fn from_toml(toml_src: &str) -> Result<Self, FakeVfsError> {
        let fixture: FixtureDoc =
            toml::from_str(toml_src).map_err(|e| FakeVfsError::Parse(e.to_string()))?;

        let mut builder = FakeVfsBuilder::new();
        for (path, entry) in fixture.entry {
            match entry.kind.as_str() {
                "dir" => {
                    builder = if entry.hidden {
                        builder.hidden_dir(&path)
                    } else {
                        builder.dir(&path)
                    };
                }
                "file" => {
                    let size = entry.size.ok_or_else(|| {
                        FakeVfsError::Other(format!("file entry `{path}` missing `size`"))
                    })?;
                    builder = if entry.hidden {
                        builder.hidden_file(&path, size)
                    } else {
                        builder.file(&path, size)
                    };
                }
                other => {
                    return Err(FakeVfsError::Other(format!(
                        "unknown kind `{other}` for entry `{path}`"
                    )));
                }
            }
        }
        Ok(builder.build())
    }

    /// Inject a fault so operations on `path` return a typed error (no panic).
    pub fn inject(&mut self, path: &VPath, fault: Fault) {
        self.faults.insert(path.display(), fault);
    }

    /// Get (creating if needed) the [`WatchScript`] for `path`.
    ///
    /// Call this before or after [`VfsProvider::watch`] on the same path —
    /// every `watch()` call for that path shares this script (see
    /// [`WatchScript`] for the exact sharing semantics).
    pub fn watch_script(&self, path: &VPath) -> WatchScript {
        self.script_for(path)
    }

    fn script_for(&self, path: &VPath) -> WatchScript {
        let mut scripts = lock_or_recover(&self.scripts);
        scripts
            .entry(path.segments().to_vec())
            .or_insert_with(WatchScript::new)
            .clone()
    }

    fn lookup(&self, path: &VPath) -> Option<&Node> {
        self.nodes.get(path.segments())
    }

    fn list_fault(&self, path: &VPath) -> Option<VfsError> {
        self.faults
            .get(&path.display())
            .map(|Fault::Error(err)| err.clone())
    }
}

#[derive(Debug, Deserialize)]
struct FixtureDoc {
    #[serde(default)]
    entry: BTreeMap<String, FixtureEntry>,
}

#[derive(Debug, Deserialize)]
struct FixtureEntry {
    kind: String,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    hidden: bool,
}

impl VfsProvider for FakeVfs {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            list: true,
            metadata: true,
            read: false,
            write: false,
            mkdir: false,
            delete: false,
            rename: false,
            watch: true,
        }
    }

    fn list(&self, path: &VPath, _opts: ListOptions) -> VfsResult<ListingStream> {
        if let Some(err) = self.list_fault(path) {
            return Err(err);
        }

        let parent = path.segments();
        let node = self.nodes.get(parent).ok_or_else(|| VfsError::NotFound {
            path: path.display(),
        })?;
        if !node.is_dir {
            return Err(VfsError::Other {
                message: format!("not a directory: {}", path.display()),
            });
        }

        let parent_len = parent.len();
        let mut entries: Vec<DirEntry> = Vec::new();
        for (child, child_node) in &self.nodes {
            if child.len() != parent_len + 1 {
                continue;
            }
            if child[..parent_len] != *parent {
                continue;
            }
            entries.push(DirEntry {
                name: child[parent_len].clone(),
                metadata: Metadata {
                    file_type: node_file_type(child_node.is_dir),
                    is_hidden: child_node.is_hidden,
                    size: child_node.size,
                    mtime: None,
                },
            });
        }

        // Stable order: directories first, then files; lexicographic within each group.
        entries.sort_by(|a, b| match (a.metadata.is_dir(), b.metadata.is_dir()) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.name.cmp(&b.name),
        });

        Ok(ListingStream::from_entries(entries))
    }

    fn metadata(&self, path: &VPath) -> VfsResult<Metadata> {
        let node = self.lookup(path).ok_or_else(|| VfsError::NotFound {
            path: path.display(),
        })?;
        Ok(Metadata {
            file_type: node_file_type(node.is_dir),
            is_hidden: node.is_hidden,
            size: node.size,
            mtime: None,
        })
    }

    fn watch(&self, path: &VPath) -> VfsResult<WatchStream> {
        Ok(self.script_for(path).subscribe())
    }
}

#[cfg(test)]
mod fake_vfs_tests {
    use super::*;
    use helm_vfs::VfsProvider;

    #[test]
    fn builder_list_returns_children() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/docs")
            .file("/docs/readme.txt", 12)
            .file("/docs/notes.md", 40)
            .build();

        let path = VPath::parse("/docs").expect("path");
        let stream = vfs
            .list(&path, ListOptions::default())
            .expect("list must succeed");
        let mut names: Vec<String> = stream.map(|r| r.expect("entry").name.display()).collect();
        names.sort();
        assert_eq!(names, vec!["notes.md".to_owned(), "readme.txt".to_owned()]);
    }

    #[test]
    fn toml_fixture_list_returns_children() {
        let toml_src = r#"
[entry."/"]
kind = "dir"

[entry."/docs"]
kind = "dir"

[entry."/docs/readme.txt"]
kind = "file"
size = 12

[entry."/docs/notes.md"]
kind = "file"
size = 40
"#;
        let vfs = FakeVfs::from_toml(toml_src).expect("fixture");
        let path = VPath::parse("/docs").expect("path");
        let stream = vfs
            .list(&path, ListOptions::default())
            .expect("list must succeed");
        let mut names: Vec<String> = stream.map(|r| r.expect("entry").name.display()).collect();
        names.sort();
        assert_eq!(names, vec!["notes.md".to_owned(), "readme.txt".to_owned()]);
    }

    #[test]
    fn metadata_and_capabilities() {
        let vfs = FakeVfs::builder().dir("/").file("/a.txt", 7).build();
        let caps = vfs.capabilities();
        assert!(caps.list);
        assert!(caps.metadata);
        assert!(caps.watch);

        let meta = vfs
            .metadata(&VPath::parse("/a.txt").expect("path"))
            .expect("metadata");
        assert!(!meta.is_dir());
        assert_eq!(meta.size, 7);
    }

    #[test]
    fn hidden_fixture_entry_propagates_through_list() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .hidden_file("/.secret", 3)
            .file("/visible.txt", 5)
            .build();

        let path = VPath::parse("/").expect("path");
        let stream = vfs
            .list(&path, ListOptions::default())
            .expect("list must succeed");
        let entries: Vec<DirEntry> = stream.map(|r| r.expect("entry")).collect();

        let hidden = entries
            .iter()
            .find(|e| e.name.display() == ".secret")
            .expect("hidden entry present");
        assert!(hidden.metadata.is_hidden);

        let visible = entries
            .iter()
            .find(|e| e.name.display() == "visible.txt")
            .expect("visible entry present");
        assert!(!visible.metadata.is_hidden);
    }

    #[test]
    fn hidden_toml_fixture_entry_propagates_through_list() {
        let toml_src = r#"
[entry."/"]
kind = "dir"

[entry."/.secret"]
kind = "file"
size = 3
hidden = true
"#;
        let vfs = FakeVfs::from_toml(toml_src).expect("fixture");
        let path = VPath::parse("/").expect("path");
        let stream = vfs
            .list(&path, ListOptions::default())
            .expect("list must succeed");
        let mut entries: Vec<DirEntry> = stream.map(|r| r.expect("entry")).collect();
        assert_eq!(entries.len(), 1);
        let entry = entries.remove(0);
        assert_eq!(entry.name.display(), ".secret");
        assert!(entry.metadata.is_hidden);
    }

    #[test]
    fn inject_list_error_returns_typed_error_not_panic() {
        let mut vfs = FakeVfs::builder().dir("/").dir("/locked").build();
        let path = VPath::parse("/locked").expect("path");
        vfs.inject(
            &path,
            Fault::Error(VfsError::Other {
                message: "injected denial".into(),
            }),
        );

        let err = vfs
            .list(&path, ListOptions::default())
            .expect_err("list must return typed error");
        match err {
            VfsError::Other { message } => assert_eq!(message, "injected denial"),
            other => panic!("expected Other, got {other:?}"),
        }
    }

    /// Shared assertion for the non-UTF-8 builder round-trip tests below:
    /// `expected` must appear in `/`'s listing with byte-exact `as_os_str()`.
    fn assert_name_round_trips_through_list(vfs: &FakeVfs, expected: &VfsName) {
        let path = VPath::parse("/").expect("root path");
        let stream = vfs
            .list(&path, ListOptions::default())
            .expect("list must succeed");
        let entries: Vec<DirEntry> = stream.map(|r| r.expect("entry")).collect();
        let found = entries
            .iter()
            .find(|e| &e.name == expected)
            .expect("non-utf8 entry present in listing");
        assert_eq!(found.name.as_os_str(), expected.as_os_str());
    }

    #[test]
    #[cfg(unix)]
    fn unix_non_utf8_builder_file_name_round_trips_through_list() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let invalid_bytes = [0x66, 0x6f, 0xff, 0x6f]; // "fo\xffo"
        let name = VfsName::from(OsStr::from_bytes(&invalid_bytes));

        let vfs = FakeVfs::builder()
            .dir("/")
            .file_named("/", name.clone(), 5)
            .build();

        assert_name_round_trips_through_list(&vfs, &name);
    }

    #[test]
    #[cfg(unix)]
    fn unix_non_utf8_builder_dir_name_round_trips_through_nested_list() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let invalid_bytes = [0x62, 0xff, 0x72]; // "b\xffr"
        let dir_name = VfsName::from(OsStr::from_bytes(&invalid_bytes));

        let vfs = FakeVfs::builder()
            .dir("/")
            .dir_named("/", dir_name.clone())
            .build();

        assert_name_round_trips_through_list(&vfs, &dir_name);

        // The non-UTF-8 directory itself must be listable (exercises lookup
        // by a VPath built from segments, not `VPath::parse`).
        let nested_path = VPath::from_segments(vec![dir_name]);
        let stream = vfs
            .list(&nested_path, ListOptions::default())
            .expect("list inside non-utf8 dir must succeed");
        assert_eq!(stream.count(), 0);
    }

    #[test]
    #[cfg(windows)]
    fn windows_non_utf8_builder_file_name_round_trips_through_list() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;

        // An unpaired surrogate is invalid UTF-16 (so lossy display mangles
        // it) but is perfectly valid as a Windows OsString component.
        let wide: Vec<u16> = vec![0x0066, 0x006f, 0xD800, 0x006f]; // "fo<surrogate>o"
        let os_string = OsString::from_wide(&wide);
        let name = VfsName::from(os_string);

        let vfs = FakeVfs::builder()
            .dir("/")
            .file_named("/", name.clone(), 5)
            .build();

        assert_name_round_trips_through_list(&vfs, &name);
    }

    #[test]
    #[cfg(windows)]
    fn windows_non_utf8_builder_dir_name_round_trips_through_nested_list() {
        use std::ffi::OsString;
        use std::os::windows::ffi::OsStringExt;

        let wide: Vec<u16> = vec![0x0062, 0xD800, 0x0072]; // "b<surrogate>r"
        let os_string = OsString::from_wide(&wide);
        let dir_name = VfsName::from(os_string);

        let vfs = FakeVfs::builder()
            .dir("/")
            .dir_named("/", dir_name.clone())
            .build();

        assert_name_round_trips_through_list(&vfs, &dir_name);

        let nested_path = VPath::from_segments(vec![dir_name]);
        let stream = vfs
            .list(&nested_path, ListOptions::default())
            .expect("list inside non-utf8 dir must succeed");
        assert_eq!(stream.count(), 0);
    }
}

#[cfg(test)]
mod watch_script_tests {
    use super::*;
    use helm_vfs::{VfsProvider, WatchEventKind};

    fn event(path: &str, kind: WatchEventKind) -> WatchEvent {
        WatchEvent {
            path: VPath::parse(path).expect("valid path"),
            kind,
        }
    }

    #[test]
    fn capabilities_watch_is_true() {
        let vfs = FakeVfs::empty();
        assert!(vfs.capabilities().watch);
    }

    #[test]
    fn scripted_burst_arrives_in_order() {
        let vfs = FakeVfs::empty();
        let path = VPath::parse("/docs").expect("path");
        let script = vfs.watch_script(&path);

        script.emit(event("/docs/a.txt", WatchEventKind::Created));
        script.emit(event("/docs/a.txt", WatchEventKind::Modified));
        script.emit(event("/docs/a.txt", WatchEventKind::Deleted));
        script.emit(event("/docs", WatchEventKind::Rescan));

        let stream = vfs.watch(&path).expect("watch must succeed");
        assert_eq!(
            stream.recv().expect("event").expect("ok"),
            event("/docs/a.txt", WatchEventKind::Created)
        );
        assert_eq!(
            stream.recv().expect("event").expect("ok"),
            event("/docs/a.txt", WatchEventKind::Modified)
        );
        assert_eq!(
            stream.recv().expect("event").expect("ok"),
            event("/docs/a.txt", WatchEventKind::Deleted)
        );
        assert_eq!(
            stream.recv().expect("event").expect("ok"),
            event("/docs", WatchEventKind::Rescan)
        );
    }

    #[test]
    fn emit_before_watch_call_is_delivered_to_returned_stream() {
        let vfs = FakeVfs::empty();
        let path = VPath::parse("/watched").expect("path");
        let script = vfs.watch_script(&path);
        script.emit(event("/watched", WatchEventKind::Created));

        let stream = vfs.watch(&path).expect("watch must succeed");
        assert_eq!(
            stream.recv().expect("event").expect("ok"),
            event("/watched", WatchEventKind::Created)
        );
    }

    #[test]
    fn emit_after_watch_call_is_delivered_to_returned_stream() {
        let vfs = FakeVfs::empty();
        let path = VPath::parse("/watched").expect("path");

        let stream = vfs.watch(&path).expect("watch must succeed");
        let script = vfs.watch_script(&path);
        script.emit(event("/watched", WatchEventKind::Modified));

        assert_eq!(
            stream.recv().expect("event").expect("ok"),
            event("/watched", WatchEventKind::Modified)
        );
    }

    #[test]
    fn emit_error_delivers_typed_error_through_stream() {
        let vfs = FakeVfs::empty();
        let path = VPath::parse("/watched").expect("path");
        let script = vfs.watch_script(&path);
        let stream = vfs.watch(&path).expect("watch must succeed");

        script.emit_error(VfsError::Other {
            message: "watch backend died".into(),
        });

        match stream.recv().expect("event") {
            Err(VfsError::Other { message }) => assert_eq!(message, "watch backend died"),
            other => panic!("expected scripted error, got {other:?}"),
        }
    }

    #[test]
    fn close_terminates_stream_after_buffered_events_drain() {
        let vfs = FakeVfs::empty();
        let path = VPath::parse("/watched").expect("path");
        let script = vfs.watch_script(&path);
        let stream = vfs.watch(&path).expect("watch must succeed");

        script.emit(event("/watched", WatchEventKind::Created));
        script.close();

        // Buffered event still delivered first...
        assert_eq!(
            stream.recv().expect("event").expect("ok"),
            event("/watched", WatchEventKind::Created)
        );
        // ...then the stream reports termination, not a hang or panic.
        assert!(stream.recv().is_none());
    }

    #[test]
    fn multiple_watch_calls_on_same_path_share_the_script() {
        let vfs = FakeVfs::empty();
        let path = VPath::parse("/watched").expect("path");
        let script = vfs.watch_script(&path);

        let stream_a = vfs.watch(&path).expect("first watch");
        let stream_b = vfs.watch(&path).expect("second watch");

        script.emit(event("/watched", WatchEventKind::Created));

        assert_eq!(
            stream_a.recv().expect("event").expect("ok"),
            event("/watched", WatchEventKind::Created)
        );
        assert_eq!(
            stream_b.recv().expect("event").expect("ok"),
            event("/watched", WatchEventKind::Created)
        );
    }

    #[test]
    fn watch_script_is_usable_from_another_thread() {
        let vfs = FakeVfs::empty();
        let path = VPath::parse("/watched").expect("path");
        let script = vfs.watch_script(&path);
        let stream = vfs.watch(&path).expect("watch must succeed");

        let handle = std::thread::spawn(move || {
            script.emit(event("/watched", WatchEventKind::Created));
            script.close();
        });

        assert_eq!(
            stream.recv().expect("event").expect("ok"),
            event("/watched", WatchEventKind::Created)
        );
        assert!(stream.recv().is_none());
        handle.join().expect("emitter thread must not panic");
    }
}
