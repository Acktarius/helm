//! Durable, named find criteria: the versioned `saved-searches.json` store.
//!
//! Default location: `<data_dir>/saved-searches.json` ([`default_path`]) —
//! the platform data directory every other user store lives in
//! (`hotlist.toml`, `session.toml`, `connections.toml`). Frontends may
//! replace the whole path: `helm-cli workspace --saved-searches-store PATH`,
//! and `HELM_SAVED_SEARCHES_FILE` in the desktop and terminal shells.
//! Criteria never travel in an environment variable. The checked example is
//! `saved-searches.json.example` beside this crate.
//!
//! # Schema (v1)
//!
//! ```json
//! {
//!   "version": 1,
//!   "searches": [
//!     { "name": "Rust sources", "criteria": { "scope": "current_pane", "name": "*.rs" } }
//!   ]
//! }
//! ```
//!
//! - `version` is required. A number other than
//!   [`SCHEMA_VERSION`] is [`SavedSearchError::UnsupportedVersion`]
//!   (checked before anything else, so a newer file is reported as newer,
//!   not as malformed); the file is never rewritten by this build.
//! - `searches` holds at most [`helm_api::SAVED_SEARCHES_MAX`] entries, in
//!   the order they were saved. Unknown fields are refused, top level and
//!   per entry.
//! - `name`: see *Names* below; unique among entries.
//! - `criteria` is a `find.start` argument object and is read exactly the
//!   way `find.start` reads one, plus the saved-search bounds
//!   ([`crate::FindStartArgs::saved_criteria`]): texts at most
//!   [`helm_api::FIND_QUERY_TEXT_MAX_BYTES`], regular expressions that
//!   compile. This build writes it in the canonical form
//!   [`helm_api::FindCriteriaDraft`] (every criterion explicit, legacy
//!   arguments mapped); a hand-written file may use any accepted form.
//!   Custom `roots` carry the folder path and, for a remote folder, its
//!   [`helm_api::RemoteRouteIdentity`] (endpoint and path — never a
//!   password or other secret). Pane scopes (`current_pane`, `both_panes`,
//!   `selected_folders`) are stored as the scope and resolve to folders only
//!   when the loaded draft is submitted. Relative ages stay relative.
//!
//! Any other violation is [`SavedSearchError::Syntax`] naming the entry and
//! the problem. A missing file is an empty store and is not created until
//! the first save.
//!
//! # Names
//!
//! Leading and trailing whitespace is trimmed and the trimmed name is what
//! is stored. It must not be empty, must hold no control character, and is
//! at most [`helm_api::SAVED_SEARCH_NAME_MAX_BYTES`] UTF-8 bytes — longer
//! names are refused, never cut. Names compare case-insensitively (Unicode
//! lowercase), both for uniqueness and for addressing an entry: `Rust`
//! and ` rust ` are one name. The stored spelling is the one last saved or
//! renamed to.
//!
//! # Operations
//!
//! [`SavedSearchStore::save`] adds a new name at the end; an existing name
//! is [`SavedSearchError::NameTaken`] unless `overwrite` is set, which
//! replaces that entry in place (its position kept, the new spelling
//! taken). [`SavedSearchStore::rename`] refuses a name another entry has;
//! re-spelling an entry's own name is allowed. Loading
//! ([`SavedSearchStore::get`]) only reads.
//!
//! # Writes
//!
//! Every mutation re-reads the file first — so an unsupported or malformed
//! file refuses the mutation and stays as it is — then writes the complete
//! document to the sibling `saved-searches.json.tmp` and renames it over the
//! target. A failed write is [`SavedSearchError::Io`] and leaves the previous
//! file intact. Nothing is cached: every read goes to the file, so no
//! caller can observe a change before it is on disk.
//!
//! # Recent searches
//!
//! The recent-searches history (workspace-find-redesign 7.2) is a second
//! versioned file beside this one, [`SavedSearchStore::recent_path`]: the
//! store's path with its extension replaced by `recent.json`
//! (`saved-searches.recent.json`; a replaced store path brings its own
//! history). The checked example is `saved-searches.recent.json.example`.
//!
//! ```json
//! { "version": 1, "recent": [ { "scope": "current_pane", "name": "*.rs" } ] }
//! ```
//!
//! - `version` ([`RECENT_SCHEMA_VERSION`]) is checked first, exactly like
//!   this file's: a newer history is reported and never rewritten.
//! - `recent` holds at most [`helm_api::RECENT_SEARCHES_MAX`] criteria
//!   objects, newest first, each read the way a saved search's `criteria`
//!   is read; unknown top-level fields are refused.
//!
//! It is a separate file, not a key of this one, on purpose: recording
//! happens on every successful search, and keeping it out of
//! `saved-searches.json` means a recording never rewrites the explicit
//! saves, clearing the history (private input — content text) touches
//! nothing else, and `saved-searches.json` stays at schema version 1 for
//! builds that predate the history. Writes and refusals follow the rules
//! above (re-read first, atomic temp + rename, typed errors naming the
//! history file).
//!
//! Whether a search is recorded is the `[find] record_recent_searches`
//! setting, applied by the workspace on a successful `find.start`
//! (`Workspace::start_find`); this store only keeps the list.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use helm_api::{
    FindCriteriaDraft, SavedSearchNameProblem, RECENT_SEARCHES_MAX, SAVED_SEARCHES_MAX,
    SAVED_SEARCH_NAME_MAX_BYTES,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::command::{FindCriteria, FindStartArgs};

/// Schema version this build reads and writes.
pub const SCHEMA_VERSION: u32 = 1;

/// Schema version of the recent-searches history this build reads and
/// writes.
pub const RECENT_SCHEMA_VERSION: u32 = 1;

/// File name of the store under the platform data directory.
const FILE_NAME: &str = "saved-searches.json";

/// Why a saved-search operation was refused or failed. In every case the
/// file on disk is as it was before the call.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SavedSearchError {
    /// The file is not JSON, breaks the schema, or holds criteria
    /// `find.start` would refuse.
    #[error("saved-searches file `{path}` could not be read: {reason}")]
    Syntax {
        /// The file.
        path: String,
        /// Parse or validation detail.
        reason: String,
    },
    /// The file declares a schema version this build does not read.
    #[error(
        "saved-searches file `{path}` declares version {found}; this build reads version {supported} and leaves the file unchanged"
    )]
    UnsupportedVersion {
        /// The file.
        path: String,
        /// Version the file declares.
        found: u64,
        /// Version this build reads and writes.
        supported: u32,
    },
    /// Resolving, reading or atomically writing the store failed, or no
    /// store is attached.
    #[error("saved-searches store I/O error at `{path}`: {reason}")]
    Io {
        /// Path (or logical store) whose operation failed.
        path: String,
        /// I/O detail.
        reason: String,
    },
    /// The name is empty, too long or holds a control character.
    #[error("invalid saved-search name `{name}`: {problem:?}")]
    InvalidName {
        /// The name as given.
        name: String,
        /// What is wrong with it.
        problem: SavedSearchNameProblem,
    },
    /// Another entry already has this name.
    #[error("a saved search named `{name}` already exists")]
    NameTaken {
        /// The existing entry's name.
        name: String,
    },
    /// No entry has this name.
    #[error("no saved search named `{name}`")]
    NotFound {
        /// The name as given.
        name: String,
    },
    /// The store already holds [`SAVED_SEARCHES_MAX`] entries.
    #[error("the store already holds the most saved searches ({max})")]
    LimitReached {
        /// Most entries a store holds.
        max: usize,
    },
}

/// One saved search: its name and complete criteria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedSearch {
    /// The stored (trimmed) name.
    pub name: String,
    /// The criteria in canonical form — a `find.start` argument object.
    pub criteria: FindCriteriaDraft,
}

/// Default on-disk path: `<data_dir>/saved-searches.json`.
pub fn default_path() -> Result<PathBuf, SavedSearchError> {
    let dir = helm_platform::paths::data_dir().map_err(|error| SavedSearchError::Io {
        path: "<platform data dir>".to_owned(),
        reason: error.to_string(),
    })?;
    Ok(dir.join(FILE_NAME))
}

/// The saved-search store at one path. Holds no entries itself: every call
/// reads (and, to change something, rewrites) the file.
#[derive(Debug, Clone)]
pub struct SavedSearchStore {
    path: PathBuf,
}

impl SavedSearchStore {
    /// A store at an injectable path.
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// A store at [`default_path`].
    pub fn open_default() -> Result<Self, SavedSearchError> {
        Ok(Self::at(default_path()?))
    }

    /// The file this store reads and writes.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Every saved search, in saved order. A missing file is empty and is
    /// not created.
    pub fn list(&self) -> Result<Vec<SavedSearch>, SavedSearchError> {
        self.read()
    }

    /// The saved search `name` addresses (trimmed, case-insensitive).
    pub fn get(&self, name: &str) -> Result<SavedSearch, SavedSearchError> {
        let searches = self.read()?;
        let index = position(&searches, name)?;
        searches
            .into_iter()
            .nth(index)
            .ok_or_else(|| not_found(name))
    }

    /// Save `criteria` under `name` and return the stored list. A new name
    /// is appended (refused at [`SAVED_SEARCHES_MAX`]); an existing one is
    /// [`SavedSearchError::NameTaken`] unless `overwrite`, which replaces it
    /// in place. `criteria` is the validated model
    /// ([`FindStartArgs::saved_criteria`]); it is stored as its
    /// [`FindCriteria::draft`].
    pub fn save(
        &self,
        name: &str,
        criteria: &FindCriteria,
        overwrite: bool,
    ) -> Result<Vec<SavedSearch>, SavedSearchError> {
        let name = valid_name(name)?;
        let mut searches = self.read()?;
        let entry = SavedSearch {
            name,
            criteria: criteria.draft(),
        };
        match find(&searches, &entry.name) {
            Some(index) if overwrite => searches[index] = entry,
            Some(index) => {
                return Err(SavedSearchError::NameTaken {
                    name: searches[index].name.clone(),
                })
            }
            None if searches.len() >= SAVED_SEARCHES_MAX => {
                return Err(SavedSearchError::LimitReached {
                    max: SAVED_SEARCHES_MAX,
                })
            }
            None => searches.push(entry),
        }
        self.write(&searches)?;
        Ok(searches)
    }

    /// Rename the entry `name` addresses to `new_name`, keeping its position
    /// and criteria; returns the stored list.
    pub fn rename(&self, name: &str, new_name: &str) -> Result<Vec<SavedSearch>, SavedSearchError> {
        let new_name = valid_name(new_name)?;
        let mut searches = self.read()?;
        let index = position(&searches, name)?;
        if let Some(other) = find(&searches, &new_name).filter(|other| *other != index) {
            return Err(SavedSearchError::NameTaken {
                name: searches[other].name.clone(),
            });
        }
        searches[index].name = new_name;
        self.write(&searches)?;
        Ok(searches)
    }

    /// Delete the entry `name` addresses; returns the stored list.
    pub fn delete(&self, name: &str) -> Result<Vec<SavedSearch>, SavedSearchError> {
        let mut searches = self.read()?;
        let index = position(&searches, name)?;
        searches.remove(index);
        self.write(&searches)?;
        Ok(searches)
    }

    /// The recent-searches history file beside this store: the store's
    /// path with its extension replaced by `recent.json`
    /// (`saved-searches.json` → `saved-searches.recent.json`). See the
    /// module's *Recent searches*.
    pub fn recent_path(&self) -> PathBuf {
        self.path.with_extension("recent.json")
    }

    /// The recent-searches history, newest first. A missing file is empty
    /// and is not created.
    pub fn recent(&self) -> Result<Vec<FindCriteriaDraft>, SavedSearchError> {
        let path = self.recent_path();
        let Some(value) = read_versioned(&path, RECENT_SCHEMA_VERSION)? else {
            return Ok(Vec::new());
        };
        let document: RawRecentDocument =
            serde_json::from_value(value).map_err(|error| syntax(&path, error.to_string()))?;
        if document.recent.len() > RECENT_SEARCHES_MAX {
            return Err(syntax(
                &path,
                format!(
                    "{} recent searches; at most {RECENT_SEARCHES_MAX}",
                    document.recent.len()
                ),
            ));
        }
        document
            .recent
            .into_iter()
            .enumerate()
            .map(|(index, raw)| {
                serde_json::from_value::<FindStartArgs>(raw)
                    .map_err(|error| error.to_string())
                    .and_then(|args| args.saved_criteria().map_err(|error| error.to_string()))
                    .map(|criteria| criteria.draft())
                    .map_err(|reason| syntax(&path, format!("recent[{index}]: {reason}")))
            })
            .collect()
    }

    /// Record `criteria` (validated with [`FindStartArgs::saved_criteria`])
    /// at the front of the history as its [`FindCriteria::draft`]: an equal
    /// entry already there moves to the front instead of repeating, and the
    /// oldest entry past [`RECENT_SEARCHES_MAX`] is dropped. Returns the
    /// stored history.
    pub fn record_recent(
        &self,
        criteria: &FindCriteria,
    ) -> Result<Vec<FindCriteriaDraft>, SavedSearchError> {
        let entry = criteria.draft();
        let mut recent = self.recent()?;
        recent.retain(|existing| *existing != entry);
        recent.insert(0, entry);
        recent.truncate(RECENT_SEARCHES_MAX);
        self.write_recent(&recent)?;
        Ok(recent)
    }

    /// Empty the history. A missing file stays missing; a file this build
    /// cannot read is refused and left as it is, like any other mutation.
    pub fn clear_recent(&self) -> Result<(), SavedSearchError> {
        let path = self.recent_path();
        // Read first: a newer or malformed history refuses the clear.
        self.recent()?;
        if !path.exists() {
            return Ok(());
        }
        self.write_recent(&[])
    }

    fn write_recent(&self, recent: &[FindCriteriaDraft]) -> Result<(), SavedSearchError> {
        write_atomically(
            &self.recent_path(),
            &RawRecentDocumentOut {
                version: RECENT_SCHEMA_VERSION,
                recent,
            },
        )
    }

    fn read(&self) -> Result<Vec<SavedSearch>, SavedSearchError> {
        let Some(value) = read_versioned(&self.path, SCHEMA_VERSION)? else {
            return Ok(Vec::new());
        };
        let document: RawDocument =
            serde_json::from_value(value).map_err(|error| self.syntax(error.to_string()))?;
        if document.searches.len() > SAVED_SEARCHES_MAX {
            return Err(self.syntax(format!(
                "{} searches; at most {SAVED_SEARCHES_MAX}",
                document.searches.len()
            )));
        }
        let mut keys = HashSet::with_capacity(document.searches.len());
        let mut searches = Vec::with_capacity(document.searches.len());
        for (index, raw) in document.searches.into_iter().enumerate() {
            let name = valid_name(&raw.name)
                .map_err(|error| self.syntax(format!("searches[{index}].name: {error}")))?;
            if name != raw.name {
                return Err(
                    self.syntax(format!("searches[{index}].name has surrounding whitespace"))
                );
            }
            if !keys.insert(key(&name)) {
                return Err(self.syntax(format!(
                    "searches[{index}].name `{name}` repeats an earlier name"
                )));
            }
            let criteria = serde_json::from_value::<FindStartArgs>(raw.criteria)
                .map_err(|error| error.to_string())
                .and_then(|args| args.saved_criteria().map_err(|error| error.to_string()))
                .map_err(|reason| {
                    self.syntax(format!("searches[{index}].criteria (`{name}`): {reason}"))
                })?;
            searches.push(SavedSearch {
                name,
                criteria: criteria.draft(),
            });
        }
        Ok(searches)
    }

    fn write(&self, searches: &[SavedSearch]) -> Result<(), SavedSearchError> {
        write_atomically(
            &self.path,
            &RawDocumentOut {
                version: SCHEMA_VERSION,
                searches: searches
                    .iter()
                    .map(|search| RawSearchOut {
                        name: &search.name,
                        criteria: &search.criteria,
                    })
                    .collect(),
            },
        )
    }

    fn syntax(&self, reason: String) -> SavedSearchError {
        syntax(&self.path, reason)
    }
}

/// Read `path` as a JSON document of schema version `supported`: `None`
/// when the file is missing. The `version` is checked before anything else,
/// so a newer file is reported as newer, not as malformed.
fn read_versioned(
    path: &Path,
    supported: u32,
) -> Result<Option<serde_json::Value>, SavedSearchError> {
    let body = match std::fs::read_to_string(path) {
        Ok(body) => body,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(io_error(path, &error)),
    };
    let value: serde_json::Value =
        serde_json::from_str(&body).map_err(|error| syntax(path, error.to_string()))?;
    match value.get("version") {
        None => Err(syntax(path, "`version` is missing".to_owned())),
        Some(version) => match version.as_u64() {
            Some(found) if found == u64::from(supported) => Ok(Some(value)),
            Some(found) => Err(SavedSearchError::UnsupportedVersion {
                path: path.display().to_string(),
                found,
                supported,
            }),
            None => Err(syntax(path, "`version` is not a whole number".to_owned())),
        },
    }
}

/// Write `document` to the sibling `<file name>.tmp` and rename it over
/// `path`, creating the parent folder first. A failure leaves `path` as it
/// was.
fn write_atomically(path: &Path, document: &impl Serialize) -> Result<(), SavedSearchError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|error| io_error(parent, &error))?;
        }
    }
    let mut body =
        serde_json::to_string_pretty(document).map_err(|error| syntax(path, error.to_string()))?;
    body.push('\n');
    let mut name = path
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();
    name.push(".tmp");
    let temp_path = path.with_file_name(name);
    std::fs::write(&temp_path, body).map_err(|error| io_error(&temp_path, &error))?;
    std::fs::rename(&temp_path, path).map_err(|error| {
        // The target is untouched; do not leave the new document behind as
        // if it were in effect.
        let _ = std::fs::remove_file(&temp_path);
        io_error(path, &error)
    })
}

fn syntax(path: &Path, reason: String) -> SavedSearchError {
    SavedSearchError::Syntax {
        path: path.display().to_string(),
        reason,
    }
}

fn io_error(path: &Path, error: &std::io::Error) -> SavedSearchError {
    SavedSearchError::Io {
        path: path.display().to_string(),
        reason: error.to_string(),
    }
}

/// Trim and check a name (see the module's *Names*).
fn valid_name(raw: &str) -> Result<String, SavedSearchError> {
    let name = raw.trim();
    let problem = if name.is_empty() {
        Some(SavedSearchNameProblem::Empty)
    } else if name.chars().any(char::is_control) {
        Some(SavedSearchNameProblem::ControlCharacter)
    } else if name.len() > SAVED_SEARCH_NAME_MAX_BYTES {
        Some(SavedSearchNameProblem::TooLong {
            max_bytes: u32::try_from(SAVED_SEARCH_NAME_MAX_BYTES).unwrap_or(u32::MAX),
        })
    } else {
        None
    };
    match problem {
        Some(problem) => Err(SavedSearchError::InvalidName {
            name: raw.to_owned(),
            problem,
        }),
        None => Ok(name.to_owned()),
    }
}

/// The comparison key of a name: trimmed, Unicode lowercase.
fn key(name: &str) -> String {
    name.trim().to_lowercase()
}

fn find(searches: &[SavedSearch], name: &str) -> Option<usize> {
    let wanted = key(name);
    searches
        .iter()
        .position(|search| key(&search.name) == wanted)
}

fn position(searches: &[SavedSearch], name: &str) -> Result<usize, SavedSearchError> {
    find(searches, name).ok_or_else(|| not_found(name))
}

fn not_found(name: &str) -> SavedSearchError {
    SavedSearchError::NotFound {
        name: name.to_owned(),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDocument {
    /// Checked before this parse (see `read_versioned`).
    #[serde(rename = "version")]
    _version: u64,
    searches: Vec<RawSearch>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSearch {
    name: String,
    criteria: serde_json::Value,
}

#[derive(Debug, Serialize)]
struct RawDocumentOut<'a> {
    version: u32,
    searches: Vec<RawSearchOut<'a>>,
}

#[derive(Debug, Serialize)]
struct RawSearchOut<'a> {
    name: &'a str,
    criteria: &'a FindCriteriaDraft,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRecentDocument {
    /// Checked before this parse (see `read_versioned`).
    #[serde(rename = "version")]
    _version: u64,
    recent: Vec<serde_json::Value>,
}

#[derive(Debug, Serialize)]
struct RawRecentDocumentOut<'a> {
    version: u32,
    recent: &'a [FindCriteriaDraft],
}
