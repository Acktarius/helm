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
//! ```
//!
//! - `kind` is `"dir"` or `"file"` (required).
//! - `size` is required for files (bytes); ignored for directories (treated as 0).
//! - Parent directories should be declared; `/` is ensured automatically.
//!
//! Load with [`FakeVfs::from_toml`].

use std::collections::BTreeMap;
use std::collections::HashMap;

use helm_vfs::{
    Capabilities, DirEntry, ListOptions, ListingStream, Metadata, Result as VfsResult, VPath,
    VfsError, VfsProvider,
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
}

/// Declarative builder for an in-memory fake filesystem tree.
#[derive(Debug)]
pub struct FakeVfsBuilder {
    nodes: BTreeMap<String, Node>,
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
            "/".to_owned(),
            Node {
                is_dir: true,
                size: 0,
            },
        );
        Self { nodes }
    }

    /// Declare a directory at an absolute path.
    pub fn dir(mut self, path: &str) -> Self {
        let key = normalize_path_key(path);
        self.nodes.insert(
            key,
            Node {
                is_dir: true,
                size: 0,
            },
        );
        self
    }

    /// Declare a file at an absolute path with the given size in bytes.
    pub fn file(mut self, path: &str, size: u64) -> Self {
        let key = normalize_path_key(path);
        self.nodes.insert(
            key,
            Node {
                is_dir: false,
                size,
            },
        );
        self
    }

    pub fn build(self) -> FakeVfs {
        FakeVfs {
            nodes: self.nodes,
            faults: HashMap::new(),
        }
    }
}

/// Deterministic in-memory [`VfsProvider`] for tests.
#[derive(Debug)]
pub struct FakeVfs {
    nodes: BTreeMap<String, Node>,
    /// Injected faults keyed by canonical path display.
    faults: HashMap<String, Fault>,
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
                    builder = builder.dir(&path);
                }
                "file" => {
                    let size = entry.size.ok_or_else(|| {
                        FakeVfsError::Other(format!("file entry `{path}` missing `size`"))
                    })?;
                    builder = builder.file(&path, size);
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

    fn lookup(&self, path: &VPath) -> Option<&Node> {
        self.nodes.get(&path.display())
    }

    fn list_fault(&self, path: &VPath) -> Option<VfsError> {
        self.faults
            .get(&path.display())
            .map(|Fault::Error(err)| err.clone())
    }
}

fn normalize_path_key(path: &str) -> String {
    match VPath::parse(path) {
        Ok(p) => p.display(),
        Err(_) => path.to_owned(),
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
            watch: false,
        }
    }

    fn list(&self, path: &VPath, _opts: ListOptions) -> VfsResult<ListingStream> {
        if let Some(err) = self.list_fault(path) {
            return Err(err);
        }

        let key = path.display();
        let node = self
            .nodes
            .get(&key)
            .ok_or_else(|| VfsError::NotFound { path: key.clone() })?;
        if !node.is_dir {
            return Err(VfsError::Other {
                message: format!("not a directory: {key}"),
            });
        }

        let prefix = if key == "/" {
            "/".to_owned()
        } else {
            format!("{key}/")
        };

        let mut entries: Vec<DirEntry> = Vec::new();
        for (child_path, child) in &self.nodes {
            if child_path == &key {
                continue;
            }
            if !child_path.starts_with(&prefix) {
                continue;
            }
            let rest = &child_path[prefix.len()..];
            if rest.is_empty() || rest.contains('/') {
                continue;
            }
            entries.push(DirEntry {
                name: rest.to_owned(),
                metadata: Metadata {
                    is_dir: child.is_dir,
                    size: child.size,
                    mtime: None,
                },
            });
        }

        // Stable order: directories first, then files; lexicographic within each group.
        entries.sort_by(|a, b| match (a.metadata.is_dir, b.metadata.is_dir) {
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
            is_dir: node.is_dir,
            size: node.size,
            mtime: None,
        })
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
        let mut names: Vec<String> = stream.map(|r| r.expect("entry").name).collect();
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
        let mut names: Vec<String> = stream.map(|r| r.expect("entry").name).collect();
        names.sort();
        assert_eq!(names, vec!["notes.md".to_owned(), "readme.txt".to_owned()]);
    }

    #[test]
    fn metadata_and_capabilities() {
        let vfs = FakeVfs::builder().dir("/").file("/a.txt", 7).build();
        let caps = vfs.capabilities();
        assert!(caps.list);
        assert!(caps.metadata);

        let meta = vfs
            .metadata(&VPath::parse("/a.txt").expect("path"))
            .expect("metadata");
        assert!(!meta.is_dir);
        assert_eq!(meta.size, 7);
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
}
