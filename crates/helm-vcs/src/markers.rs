use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::Status;

#[cfg(windows)]
use helm_platform::environment::{names_equal, EnvironmentName as NameKey};
#[cfg(not(windows))]
use std::ffi::OsString as NameKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryMarker {
    Change {
        /// Git porcelain XY, in index then worktree order.
        markers: [u8; 2],
        conflict: bool,
    },
    Folder {
        changed_descendants: usize,
    },
}

/// Build once from a completed scan and reuse for every window of that generation.
/// Pending or failed initial scans are represented by the absence of an index.
#[derive(Debug)]
pub struct MarkerIndex {
    root: PathBuf,
    changes: BTreeMap<Vec<NameKey>, EntryMarker>,
    folders: BTreeMap<Vec<NameKey>, usize>,
}

impl MarkerIndex {
    pub fn new(root: &Path, status: &Status) -> Self {
        let mut index = Self {
            root: root.to_owned(),
            changes: BTreeMap::new(),
            folders: BTreeMap::new(),
        };
        for change in &status.changes {
            // A lossy path from the parser cannot identify a Windows listing row.
            if !change.can_jump {
                continue;
            }
            let Some(mut key) = change.path.iter().map(name_key).collect::<Option<Vec<_>>>() else {
                continue;
            };
            index.changes.insert(
                key.clone(),
                EntryMarker::Change {
                    markers: change.markers,
                    conflict: change.conflict,
                },
            );
            // Only the destination contributes for renames. The old directory
            // may still exist, but it no longer contains that changed path.
            while key.pop().is_some() && !key.is_empty() {
                *index.folders.entry(key.clone()).or_default() += 1;
            }
        }
        index
    }

    /// The directory and worktree root must use the same path namespace.
    /// An absent marker means the completed scan had no match for this row.
    pub fn lookup(
        &self,
        directory: &Path,
        name: &OsStr,
        is_directory: bool,
    ) -> Option<EntryMarker> {
        if Path::new(name).file_name() != Some(name) {
            return None;
        }
        let relative = relative_to(directory, &self.root)?;
        let key = relative
            .iter()
            .chain(std::iter::once(name))
            .map(name_key)
            .collect::<Option<Vec<_>>>()?;
        // Git may report a directory as a changed path itself, e.g. a submodule.
        if let Some(marker) = self.changes.get(&key) {
            return Some(*marker);
        }
        if is_directory {
            let changed_descendants = *self.folders.get(&key)?;
            return Some(EntryMarker::Folder {
                changed_descendants,
            });
        }
        None
    }
}

fn name_key(name: &OsStr) -> Option<NameKey> {
    #[cfg(windows)]
    return name.to_str().map(NameKey::new);
    #[cfg(not(windows))]
    Some(name.to_owned())
}

fn relative_to<'a>(directory: &'a Path, root: &Path) -> Option<&'a Path> {
    if let Ok(relative) = directory.strip_prefix(root) {
        return Some(relative);
    }
    #[cfg(windows)]
    {
        let mut components = directory.components();
        for expected in root.components() {
            let actual = components.next()?.as_os_str();
            let expected = expected.as_os_str();
            if actual != expected && !names_equal(actual.to_str()?, expected.to_str()?) {
                return None;
            }
        }
        Some(components.as_path())
    }
    #[cfg(not(windows))]
    None
}
