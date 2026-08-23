//! Durable, ordered hotlist storage.
//!
//! The checked schema is a versioned TOML document. A missing file yields
//! an empty [`Hotlist`], while malformed data fails without changing the
//! live workspace. Mutations reload the latest file before applying an
//! upsert, then publish through a sibling temporary file and rename.
//!
//! # Schema (v1)
//!
//! ```toml
//! version = 1
//!
//! [[entry]]
//! name = "Projects"
//! path = "/home/me/Projects"
//! ```
//!
//! `version` may be omitted for legacy v1 files. Entry names must be unique,
//! paths must parse as absolute [`VPath`] values, order is preserved, and
//! unknown fields are rejected. See `hotlist.toml.example` beside this crate.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use helm_vfs::VPath;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::workspace::Hotlist;

/// Schema version this build reads and writes.
pub const SCHEMA_VERSION: u32 = 1;

/// Errors produced while loading or saving the hotlist.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum HotlistError {
    /// The document is invalid TOML, has an invalid field, repeats a name,
    /// or contains a path that is not a valid absolute [`VPath`].
    #[error("hotlist file `{path}` could not be parsed: {reason}")]
    Syntax {
        /// The file that failed validation.
        path: String,
        /// Human-readable parse or validation detail.
        reason: String,
    },
    /// The document declares a schema version this build does not support.
    #[error(
        "hotlist file declares unsupported version {found} (this build supports version {supported})"
    )]
    UnsupportedVersion {
        /// Version declared by the document.
        found: u64,
        /// Version supported by this build.
        supported: u32,
    },
    /// Resolving, reading, or atomically writing the store failed.
    #[error("hotlist store I/O error at `{path}`: {reason}")]
    Io {
        /// Path whose operation failed.
        path: String,
        /// Human-readable I/O detail.
        reason: String,
    },
}

/// Default on-disk path: `<data_dir>/hotlist.toml`.
pub fn default_path() -> Result<PathBuf, HotlistError> {
    let dir = helm_platform::paths::data_dir().map_err(|error| HotlistError::Io {
        path: "<platform data dir>".to_owned(),
        reason: error.to_string(),
    })?;
    Ok(dir.join("hotlist.toml"))
}

/// Durable TOML store for the ordered directory hotlist.
#[derive(Debug, Clone)]
pub struct HotlistStore {
    path: PathBuf,
}

impl HotlistStore {
    /// Create a store at an injectable path.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Create a store at [`default_path`].
    pub fn open_default() -> Result<Self, HotlistError> {
        Ok(Self::at(default_path()?))
    }

    /// Return the target path read and written by this store.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load the ordered hotlist. A missing target is an empty hotlist and
    /// does not create a file. A stale temporary sibling is ignored.
    pub fn load(&self) -> Result<Hotlist, HotlistError> {
        let body = match std::fs::read_to_string(&self.path) {
            Ok(body) => body,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Hotlist::default());
            }
            Err(error) => return Err(self.io_error(&self.path, error)),
        };

        self.parse(&body)
    }

    /// Reload the latest target, update an existing name in place or append
    /// a new one, then atomically save and return the persisted order.
    pub fn upsert(&self, name: impl Into<String>, path: VPath) -> Result<Hotlist, HotlistError> {
        let mut hotlist = self.load()?;
        hotlist.add(name.into(), path);
        self.save(&hotlist)?;
        Ok(hotlist)
    }

    fn parse(&self, body: &str) -> Result<Hotlist, HotlistError> {
        let document: RawHotlistDocument =
            toml::from_str(body).map_err(|error| HotlistError::Syntax {
                path: self.path.display().to_string(),
                reason: error.to_string(),
            })?;

        if document.version != u64::from(SCHEMA_VERSION) {
            return Err(HotlistError::UnsupportedVersion {
                found: document.version,
                supported: SCHEMA_VERSION,
            });
        }

        let mut names = HashSet::with_capacity(document.entry.len());
        let mut hotlist = Hotlist::default();
        for entry in document.entry {
            if !names.insert(entry.name.clone()) {
                return Err(HotlistError::Syntax {
                    path: self.path.display().to_string(),
                    reason: format!("duplicate hotlist entry name `{}`", entry.name),
                });
            }
            let path = VPath::parse(&entry.path).map_err(|error| HotlistError::Syntax {
                path: self.path.display().to_string(),
                reason: format!("invalid path for entry `{}`: {error}", entry.name),
            })?;
            hotlist.add(entry.name, path);
        }
        Ok(hotlist)
    }

    fn save(&self, hotlist: &Hotlist) -> Result<(), HotlistError> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|error| self.io_error(parent, error))?;
            }
        }

        let document = RawHotlistDocumentOut {
            version: SCHEMA_VERSION,
            entry: hotlist
                .entries()
                .iter()
                .map(|entry| RawHotlistEntryOut {
                    name: &entry.name,
                    path: entry.path.display(),
                })
                .collect(),
        };
        let body = toml::to_string_pretty(&document).map_err(|error| HotlistError::Syntax {
            path: self.path.display().to_string(),
            reason: error.to_string(),
        })?;

        let temp_path = self.temp_path();
        std::fs::write(&temp_path, body).map_err(|error| self.io_error(&temp_path, error))?;
        std::fs::rename(&temp_path, &self.path).map_err(|error| self.io_error(&self.path, error))
    }

    fn temp_path(&self) -> PathBuf {
        let mut name = self
            .path
            .file_name()
            .map(|name| name.to_os_string())
            .unwrap_or_default();
        name.push(".tmp");
        self.path.with_file_name(name)
    }

    fn io_error(&self, path: &Path, error: std::io::Error) -> HotlistError {
        HotlistError::Io {
            path: path.display().to_string(),
            reason: error.to_string(),
        }
    }
}

fn default_version() -> u64 {
    u64::from(SCHEMA_VERSION)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHotlistDocument {
    #[serde(default = "default_version")]
    version: u64,
    #[serde(default)]
    entry: Vec<RawHotlistEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHotlistEntry {
    name: String,
    path: String,
}

#[derive(Debug, Serialize)]
struct RawHotlistDocumentOut<'a> {
    version: u32,
    entry: Vec<RawHotlistEntryOut<'a>>,
}

#[derive(Debug, Serialize)]
struct RawHotlistEntryOut<'a> {
    name: &'a str,
    path: String,
}
