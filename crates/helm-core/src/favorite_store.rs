//! V2 favorites transactions, v1 migration and exclusive rollback backup.
use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use helm_api::{FavoriteMutation, FavoriteMutationResult, FavoriteRecord, FavoriteTarget};
use helm_vfs::VPath;
use serde::Deserialize;

use crate::favorites::{
    favorite_local_target, invalid, FavoriteError, FavoriteSnapshot, MAX_FAVORITES_FILE_BYTES,
};

const LOCK_WAIT: Duration = Duration::from_millis(500);

#[derive(Debug, Clone)]
pub struct FavoriteStore {
    path: PathBuf,
}

pub(crate) struct FavoriteTransactionFailure {
    pub error: FavoriteError,
    pub store_invalid: bool,
}

impl From<FavoriteError> for FavoriteTransactionFailure {
    fn from(error: FavoriteError) -> Self {
        Self {
            store_invalid: matches!(
                &error,
                FavoriteError::Syntax { .. }
                    | FavoriteError::UnsupportedVersion { .. }
                    | FavoriteError::Io { .. }
            ),
            error,
        }
    }
}

/// Cheap invalidation data observed from the same open file as its contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FavoriteFileStamp {
    len: u64,
    modified: Option<std::time::SystemTime>,
    created: Option<std::time::SystemTime>,
}

impl FavoriteFileStamp {
    fn from_metadata(metadata: &std::fs::Metadata) -> Self {
        Self {
            len: metadata.len(),
            modified: metadata.modified().ok(),
            created: metadata.created().ok(),
        }
    }
}

impl FavoriteStore {
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn backup_path(&self) -> PathBuf {
        sibling(&self.path, ".v1.bak")
    }
    pub fn open_default() -> Result<Self, FavoriteError> {
        Ok(Self::at(crate::hotlist_default_path()?))
    }

    /// Legacy Rust entry point: labels no longer overwrite another target.
    pub fn upsert(
        &self,
        name: impl Into<String>,
        path: VPath,
    ) -> Result<FavoriteSnapshot, FavoriteError> {
        self.mutate(
            None,
            FavoriteMutation::Add {
                record: FavoriteRecord::folder(String::new(), name, favorite_local_target(&path)),
            },
        )
        .map(|(snapshot, _)| snapshot)
    }

    /// V2 reads need no writer lock. Legacy conversion re-reads under the lock;
    /// another migrating process's already-published IDs are then authoritative.
    pub fn load(&self) -> Result<FavoriteSnapshot, FavoriteError> {
        self.load_observed().map(|(snapshot, _)| snapshot)
    }

    pub(crate) fn stamp(&self) -> Result<Option<FavoriteFileStamp>, FavoriteError> {
        match std::fs::metadata(&self.path) {
            Ok(metadata) => Ok(Some(FavoriteFileStamp::from_metadata(&metadata))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(self.io(&self.path, error)),
        }
    }

    pub(crate) fn load_observed(
        &self,
    ) -> Result<(FavoriteSnapshot, Option<FavoriteFileStamp>), FavoriteError> {
        let Some((body, stamp)) = self.read_observed()? else {
            return Ok((FavoriteSnapshot::default(), None));
        };
        if self.version(&body)? == 2 {
            return Ok((self.parse_v2(&body)?, Some(stamp)));
        }
        let _lock = self.lock()?;
        self.load_locked()?;
        // Reopen the published v2 file while serialized. Its contents and
        // marker must describe the same file, even across atomic replacement.
        let Some((body, stamp)) = self.read_observed()? else {
            return Ok((FavoriteSnapshot::default(), None));
        };
        Ok((self.parse_v2(&body)?, Some(stamp)))
    }

    pub fn mutate(
        &self,
        expected_revision: Option<&str>,
        mutation: FavoriteMutation,
    ) -> Result<(FavoriteSnapshot, FavoriteMutationResult), FavoriteError> {
        self.transaction(expected_revision, mutation)
            .map(|(snapshot, _, result)| (snapshot, result))
            .map_err(|failure| failure.error)
    }

    pub(crate) fn transaction(
        &self,
        expected_revision: Option<&str>,
        mutation: FavoriteMutation,
    ) -> Result<
        (FavoriteSnapshot, FavoriteSnapshot, FavoriteMutationResult),
        FavoriteTransactionFailure,
    > {
        let _lock = self.lock()?;
        let mut snapshot = self
            .load_locked()
            .map_err(|error| FavoriteTransactionFailure {
                error,
                store_invalid: true,
            })?;
        if expected_revision.is_some_and(|expected| snapshot.revision() != expected) {
            return Err(FavoriteError::Conflict.into());
        }
        let before = snapshot.clone();
        let record_id = self.apply(&mut snapshot, mutation)?;
        snapshot.validate()?;
        let changed = snapshot != before;
        if changed {
            snapshot.revision = snapshot
                .revision
                .checked_add(1)
                .ok_or_else(|| invalid("revision", "Store revision exhausted"))?;
            self.publish(&snapshot)?;
        }
        let result = FavoriteMutationResult {
            revision: snapshot.revision(),
            record_id,
            changed,
            undo_token: None,
        };
        Ok((snapshot, before, result))
    }

    /// Undo restores metadata only, and never rewinds the store's revision.
    pub fn restore(
        &self,
        expected_revision: &str,
        previous: &FavoriteSnapshot,
    ) -> Result<FavoriteSnapshot, FavoriteError> {
        let _lock = self.lock()?;
        let current = self.load_locked()?;
        if current.revision() != expected_revision {
            return Err(FavoriteError::Conflict);
        }
        let mut restored = previous.clone();
        restored.revision = current
            .revision
            .checked_add(1)
            .ok_or_else(|| invalid("revision", "Store revision exhausted"))?;
        restored.validate()?;
        self.publish(&restored)?;
        Ok(restored)
    }

    fn apply(
        &self,
        snapshot: &mut FavoriteSnapshot,
        mutation: FavoriteMutation,
    ) -> Result<Option<String>, FavoriteError> {
        match mutation {
            FavoriteMutation::Add { mut record } => {
                if record
                    .place
                    .targets()
                    .any(|place| matches!(place.target, FavoriteTarget::UnresolvedLegacy { .. }))
                {
                    return Err(invalid("target", "Choose a durable local folder or saved connection; unresolved targets are retained only by migration"));
                }
                // Refuse unsupported place content before the duplicate reveal,
                // so a preset on an already saved target is never "unchanged".
                crate::favorites::validate_v2_place(&record.place)?;
                // Folder identity only; a pair's own identity rule is task 2.1.
                if let Some(existing) = record.folder_target().and_then(|target| {
                    snapshot
                        .favorite
                        .iter()
                        .find(|saved| saved.folder_target() == Some(target))
                }) {
                    return Ok(Some(existing.id.clone()));
                }
                if record.id.is_empty() {
                    let used = snapshot
                        .favorite
                        .iter()
                        .map(|record| record.id.clone())
                        .collect();
                    record.id = crate::connections::generate_record_id(&used);
                }
                let id = record.id.clone();
                snapshot.favorite.push(record);
                Ok(Some(id))
            }
            FavoriteMutation::Edit { record } => {
                let existing = snapshot
                    .favorite
                    .iter_mut()
                    .find(|saved| saved.id == record.id)
                    .ok_or_else(|| FavoriteError::NotFound {
                        id: record.id.clone(),
                    })?;
                let id = record.id.clone();
                *existing = record;
                Ok(Some(id))
            }
            FavoriteMutation::Remove { id } => {
                let index = snapshot
                    .favorite
                    .iter()
                    .position(|record| record.id == id)
                    .ok_or_else(|| FavoriteError::NotFound { id: id.clone() })?;
                snapshot.favorite.remove(index);
                Ok(Some(id))
            }
            FavoriteMutation::Reorder { id, before } => {
                reorder(&mut snapshot.favorite, &id, before.as_deref(), |record| {
                    &record.id
                })?;
                Ok(Some(id))
            }
            FavoriteMutation::ReorderGroup { id, before } => {
                reorder(&mut snapshot.group, &id, before.as_deref(), |group| {
                    &group.id
                })?;
                Ok(None)
            }
            FavoriteMutation::SaveGroup { mut group } => {
                if group.id.is_empty() {
                    let used = snapshot
                        .group
                        .iter()
                        .map(|group| group.id.clone())
                        .collect();
                    group.id = crate::connections::generate_record_id(&used);
                    snapshot.group.push(group);
                } else {
                    let existing = snapshot
                        .group
                        .iter_mut()
                        .find(|saved| saved.id == group.id)
                        .ok_or_else(|| FavoriteError::NotFound {
                            id: group.id.clone(),
                        })?;
                    *existing = group;
                }
                Ok(None)
            }
            FavoriteMutation::RemoveGroup { id } => {
                let index = snapshot
                    .group
                    .iter()
                    .position(|group| group.id == id)
                    .ok_or_else(|| FavoriteError::NotFound { id: id.clone() })?;
                snapshot.group.remove(index);
                for record in &mut snapshot.favorite {
                    if record.group_id.as_deref() == Some(&id) {
                        record.group_id = None;
                    }
                }
                Ok(None)
            }
            FavoriteMutation::Undo { .. } => Err(invalid(
                "undo",
                "Undo requires the workspace's retained token",
            )),
        }
    }

    fn read(&self) -> Result<Option<String>, FavoriteError> {
        self.read_observed()
            .map(|observed| observed.map(|(body, _)| body))
    }

    fn read_observed(&self) -> Result<Option<(String, FavoriteFileStamp)>, FavoriteError> {
        let file = match File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(self.io(&self.path, error)),
        };
        let stamp = FavoriteFileStamp::from_metadata(
            &file
                .metadata()
                .map_err(|error| self.io(&self.path, error))?,
        );
        if stamp.len > MAX_FAVORITES_FILE_BYTES {
            return Err(FavoriteError::Limit {
                field: "file".into(),
                max: MAX_FAVORITES_FILE_BYTES,
            });
        }
        let mut bytes = Vec::new();
        file.take(MAX_FAVORITES_FILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| self.io(&self.path, error))?;
        if bytes.len() as u64 > MAX_FAVORITES_FILE_BYTES {
            return Err(FavoriteError::Limit {
                field: "file".into(),
                max: MAX_FAVORITES_FILE_BYTES,
            });
        }
        String::from_utf8(bytes)
            .map(|body| Some((body, stamp)))
            .map_err(|error| self.syntax(error.to_string()))
    }

    fn version(&self, body: &str) -> Result<u64, FavoriteError> {
        let value: toml::Value =
            toml::from_str(body).map_err(|error| self.syntax(error.to_string()))?;
        let version = match value.get("version") {
            None => 1,
            Some(value) => value
                .as_integer()
                .and_then(|value| u64::try_from(value).ok())
                .ok_or_else(|| self.syntax("version must be a nonnegative integer".into()))?,
        };
        if !matches!(version, 1 | 2) {
            return Err(FavoriteError::UnsupportedVersion {
                found: version,
                supported: 2,
            });
        }
        Ok(version)
    }

    fn parse_v2(&self, body: &str) -> Result<FavoriteSnapshot, FavoriteError> {
        let snapshot: FavoriteSnapshot =
            toml::from_str(body).map_err(|error| self.syntax(error.to_string()))?;
        if snapshot.has_places() {
            // Same typed rejection as before the model could hold places.
            return Err(self
                .syntax("a version 2 document cannot hold pair favorites or view presets".into()));
        }
        snapshot.validate()?;
        Ok(snapshot)
    }

    fn load_locked(&self) -> Result<FavoriteSnapshot, FavoriteError> {
        let Some(body) = self.read()? else {
            return Ok(FavoriteSnapshot::default());
        };
        if self.version(&body)? == 2 {
            return self.parse_v2(&body);
        }
        let legacy: LegacyDocument =
            toml::from_str(&body).map_err(|error| self.syntax(error.to_string()))?;
        let mut names = HashSet::new();
        let mut ids = HashSet::new();
        let mut snapshot = FavoriteSnapshot::default();
        for entry in legacy.entry {
            if !names.insert(entry.name.clone()) {
                return Err(self.syntax(format!("duplicate hotlist entry name `{}`", entry.name)));
            }
            let path = VPath::parse(&entry.path).map_err(|error| self.syntax(error.to_string()))?;
            let target = if path
                .segments()
                .first()
                .is_some_and(|name| name.as_os_str() == "remote")
            {
                FavoriteTarget::UnresolvedLegacy { path: entry.path, reason: "Legacy runtime mount has no saved connection ID. Choose its connection to repair it.".into() }
            } else if path
                .segments()
                .iter()
                .any(|name| helm_vfs::is_archive_extension(&name.display()))
            {
                FavoriteTarget::UnresolvedLegacy { path: entry.path, reason: "Legacy path may refer to a runtime archive. Edit it to an explicit local folder or remove it.".into() }
            } else {
                favorite_local_target(&path)
            };
            let id = crate::connections::generate_record_id(&ids);
            ids.insert(id.clone());
            snapshot
                .favorite
                .push(FavoriteRecord::folder(id, entry.name, target));
        }
        snapshot.validate()?;
        let backup = self.backup_path();
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&backup)
        {
            Ok(mut file) => {
                if let Err(error) = file
                    .write_all(body.as_bytes())
                    .and_then(|()| file.sync_all())
                {
                    drop(file);
                    let _ = std::fs::remove_file(&backup);
                    return Err(self.io(&backup, error));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                let file = File::open(&backup).map_err(|error| self.io(&backup, error))?;
                let mut bytes = Vec::new();
                file.take(MAX_FAVORITES_FILE_BYTES + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|error| self.io(&backup, error))?;
                if bytes != body.as_bytes() {
                    return Err(self.io(&backup, std::io::Error::new(std::io::ErrorKind::AlreadyExists, "The rollback backup contains different data; keep it and choose another store path")));
                }
            }
            Err(error) => return Err(self.io(&backup, error)),
        }
        self.publish(&snapshot)?;
        Ok(snapshot)
    }

    fn publish(&self, snapshot: &FavoriteSnapshot) -> Result<(), FavoriteError> {
        let body =
            toml::to_string_pretty(snapshot).map_err(|error| self.syntax(error.to_string()))?;
        if body.len() as u64 > MAX_FAVORITES_FILE_BYTES {
            return Err(FavoriteError::Limit {
                field: "file".into(),
                max: MAX_FAVORITES_FILE_BYTES,
            });
        }
        crate::atomic_file::write(&self.path, body.as_bytes())
            .map_err(|error| self.io(&self.path, error))
    }

    /// The persistent lock inode is never removed. The OS releases the lock if
    /// a process dies; age-based stale lock stealing is unnecessary and unsafe.
    fn lock(&self) -> Result<File, FavoriteError> {
        if let Some(parent) = self
            .path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent).map_err(|error| self.io(parent, error))?;
        }
        let path = sibling(&self.path, ".lock");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|error| self.io(&path, error))?;
        let started = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(file),
                Err(std::fs::TryLockError::WouldBlock) => {}
                Err(std::fs::TryLockError::Error(error)) => return Err(self.io(&path, error)),
            }
            if started.elapsed() >= LOCK_WAIT {
                return Err(FavoriteError::Busy);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn io(&self, path: &Path, error: std::io::Error) -> FavoriteError {
        FavoriteError::Io {
            path: path.display().to_string(),
            reason: error.to_string(),
        }
    }
    fn syntax(&self, reason: String) -> FavoriteError {
        FavoriteError::Syntax {
            path: self.path.display().to_string(),
            reason,
        }
    }
}

fn reorder<T>(
    entries: &mut Vec<T>,
    id: &str,
    before: Option<&str>,
    identity: impl Fn(&T) -> &str,
) -> Result<(), FavoriteError> {
    let from = entries
        .iter()
        .position(|entry| identity(entry) == id)
        .ok_or_else(|| FavoriteError::NotFound { id: id.into() })?;
    if before == Some(id) {
        return Ok(());
    }
    if before.is_some_and(|before| !entries.iter().any(|entry| identity(entry) == before)) {
        return Err(invalid("order", "The destination record no longer exists"));
    }
    let entry = entries.remove(from);
    let to = before
        .and_then(|before| entries.iter().position(|entry| identity(entry) == before))
        .unwrap_or(entries.len());
    entries.insert(to, entry);
    Ok(())
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path
        .file_name()
        .map_or_else(Default::default, |name| name.to_os_string());
    name.push(suffix);
    path.with_file_name(name)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyDocument {
    #[serde(default, rename = "version")]
    _version: Option<u64>,
    #[serde(default)]
    entry: Vec<LegacyEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyEntry {
    name: String,
    path: String,
}
