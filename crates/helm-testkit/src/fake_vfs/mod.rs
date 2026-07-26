//! In-memory [`FakeVfs`] for deterministic VFS tests.
//!
//! `helm-testkit` is a product in its own right (`ARCHITECTURE.md` §8.1):
//! every core test's notion of "what a filesystem does" comes from here, so
//! this provider is held to the same standard as a shipping one.
//!
//! # Where things live
//!
//! | Module | Owns |
//! | --- | --- |
//! | [`model`] | the filesystem model: nodes, staging, and the write-side semantics |
//! | [`handles`] | the streaming read/write handles over that model |
//! | [`fixture`] | declarative construction: the builder and the TOML loader |
//! | [`faults`] | fault injection — what fails, and (later) when |
//! | [`watch`] | scripted watch feeds |
//!
//! This module is the provider surface only: it checks faults, takes the
//! lock, and delegates. The split exists because the harness is still
//! growing — a fault *scheduler* and a crash-simulation substrate both land
//! next, and retrofitting them into one file is what the split prevents.
//!
//! Behaviour is identical on every platform, including for names a real
//! filesystem would fold, reject, or normalise: the fake stores exactly the
//! [`VfsName`] bytes it was given.

mod faults;
mod fixture;
mod handles;
mod model;
mod util;
mod watch;
#[cfg(test)]
mod write_tests;

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use helm_vfs::{
    Capabilities, DeleteMode, ListOptions, ListingStream, Metadata, ReadHandle, RenameOptions,
    Result as VfsResult, VPath, VfsProvider, WatchStream, WriteHandle, WriteOptions,
};

pub use faults::Fault;
pub use fixture::{FakeVfsBuilder, FakeVfsError};
pub use watch::WatchScript;

use faults::FaultTable;
use handles::StagedWriteSink;
use model::{Key, Node, Tree};
use util::lock_or_recover;

/// Deterministic in-memory [`VfsProvider`] for tests.
#[derive(Debug)]
pub struct FakeVfs {
    /// The medium. Shared with every live write handle, which is why it is an
    /// `Arc<Mutex<_>>` rather than plain ownership: `VfsProvider::write` takes
    /// `&self`, and the handle it returns outlives the call.
    tree: Arc<Mutex<Tree>>,
    /// Injected faults keyed by canonical path display.
    faults: FaultTable,
    /// Scripted watch feeds, keyed by watched path segments.
    scripts: Mutex<HashMap<Key, WatchScript>>,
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

    pub(crate) fn from_nodes(nodes: BTreeMap<Key, Node>) -> Self {
        Self {
            tree: Arc::new(Mutex::new(Tree::new(nodes))),
            faults: FaultTable::default(),
            scripts: Mutex::new(HashMap::new()),
        }
    }

    /// Load a tree from the TOML fixture schema documented in [`fixture`].
    pub fn from_toml(toml_src: &str) -> Result<Self, FakeVfsError> {
        fixture::from_toml(toml_src)
    }

    /// Inject a fault so operations on `path` return a typed error (no panic).
    pub fn inject(&mut self, path: &VPath, fault: Fault) {
        self.faults.insert(path, fault);
    }

    /// How many writes have been accepted but neither published nor
    /// discarded.
    ///
    /// Medium inspection for abandonment tests: "nothing is enumerable" is
    /// necessary but not sufficient — a staging slot that leaks is invisible
    /// to `list` and still a leak. Zero after every handle is done is the
    /// stronger assertion, and it is the one that fails if publication ever
    /// starts happening somewhere other than `finish`.
    pub fn in_flight_writes(&self) -> usize {
        lock_or_recover(&self.tree).staged_write_count()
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
}

impl VfsProvider for FakeVfs {
    /// Every flag is `true`, and each one is an obligation the tests in this
    /// module discharge against the contract on [`VfsProvider`] — including
    /// `atomic_publish`, which the fake honours by staging content outside
    /// the node map entirely (see [`model`]).
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            list: true,
            metadata: true,
            read: true,
            write: true,
            mkdir: true,
            delete: true,
            rename: true,
            watch: true,
            atomic_publish: true,
        }
    }

    fn list(&self, path: &VPath, _opts: ListOptions) -> VfsResult<ListingStream> {
        if let Some(err) = self.faults.error_for(path) {
            return Err(err);
        }
        let entries = lock_or_recover(&self.tree).children(path)?;
        Ok(ListingStream::from_entries(entries))
    }

    fn metadata(&self, path: &VPath) -> VfsResult<Metadata> {
        lock_or_recover(&self.tree).metadata(path)
    }

    fn read(&self, path: &VPath) -> VfsResult<ReadHandle> {
        lock_or_recover(&self.tree).open_read(path)
    }

    fn write(&self, path: &VPath, _opts: WriteOptions) -> VfsResult<WriteHandle> {
        let stage = lock_or_recover(&self.tree).begin_write(path)?;
        Ok(WriteHandle::new(Box::new(StagedWriteSink::new(
            Arc::clone(&self.tree),
            path.clone(),
            stage,
        ))))
    }

    fn mkdir(&self, path: &VPath) -> VfsResult<()> {
        lock_or_recover(&self.tree).mkdir(path)
    }

    fn delete(&self, path: &VPath, mode: DeleteMode) -> VfsResult<()> {
        lock_or_recover(&self.tree).delete(path, mode)
    }

    fn rename(&self, from: &VPath, to: &VPath, opts: RenameOptions) -> VfsResult<()> {
        lock_or_recover(&self.tree).rename(from, to, opts)
    }

    fn watch(&self, path: &VPath) -> VfsResult<WatchStream> {
        Ok(self.script_for(path).subscribe())
    }
}

#[cfg(test)]
mod read_side_tests {
    use super::*;
    use helm_vfs::{DirEntry, VfsError, VfsName};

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
    fn metadata_reports_kind_and_size() {
        let vfs = FakeVfs::builder().dir("/").file("/a.txt", 7).build();

        let meta = vfs
            .metadata(&VPath::parse("/a.txt").expect("path"))
            .expect("metadata");
        assert!(!meta.is_dir());
        assert_eq!(meta.size, 7);
    }

    #[test]
    fn listing_a_file_is_not_a_directory_not_a_generic_error() {
        let vfs = FakeVfs::builder().dir("/").file("/a.txt", 7).build();
        let path = VPath::parse("/a.txt").expect("path");

        match vfs.list(&path, ListOptions::default()) {
            Err(VfsError::NotADirectory { path: reported }) => assert_eq!(reported, "/a.txt"),
            other => panic!("expected NotADirectory, got {other:?}"),
        }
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
