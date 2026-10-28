//! Validated favorite identities; presentation never substitutes for an exact path.
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use helm_api::{FavoriteGroup, FavoritePathSegment, FavoriteRecord, FavoriteTarget};
use helm_vfs::{VPath, VfsName};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MAX_FAVORITES: usize = 10_000;
pub const MAX_FAVORITE_GROUPS: usize = 256;
pub const MAX_FAVORITE_NAME_BYTES: usize = 256;
pub const MAX_FAVORITE_ALIAS_BYTES: usize = 64;
pub const MAX_FAVORITE_TARGET_BYTES: usize = 64 * 1024;
pub const MAX_FAVORITES_FILE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum FavoriteError {
    #[error("favorites file `{path}` is invalid: {reason}")]
    Syntax { path: String, reason: String },
    #[error("favorites file version {found} is unsupported; this build writes version 2")]
    UnsupportedVersion { found: u64, supported: u32 },
    #[error("favorites store I/O at `{path}`: {reason}")]
    Io { path: String, reason: String },
    #[error("Another Helm process is writing favorites. Retry in a moment.")]
    Busy,
    #[error("Favorites changed since this editor loaded them. Reload before saving.")]
    Conflict,
    #[error("{field} exceeds its limit of {max}")]
    Limit { field: String, max: u64 },
    #[error("{field}: {reason}")]
    Validation { field: String, reason: String },
    #[error("Favorite or group `{id}` no longer exists")]
    NotFound { id: String },
    #[error("More than one favorite is named `{name}`; select its stable ID")]
    Ambiguous { name: String },
}

pub(crate) fn invalid(field: &str, reason: impl Into<String>) -> FavoriteError {
    FavoriteError::Validation {
        field: field.into(),
        reason: reason.into(),
    }
}

pub(crate) fn limit(field: &str, max: usize) -> FavoriteError {
    FavoriteError::Limit {
        field: field.into(),
        max: max as u64,
    }
}

/// Store revision includes validated content, so a manual edit that leaves the
/// numeric revision unchanged still invalidates an open editor's token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FavoriteSnapshot {
    pub(crate) version: u32,
    pub(crate) revision: u64,
    #[serde(default)]
    pub(crate) group: Vec<FavoriteGroup>,
    #[serde(default)]
    pub(crate) favorite: Vec<FavoriteRecord>,
}

impl Default for FavoriteSnapshot {
    fn default() -> Self {
        Self {
            version: 2,
            revision: 0,
            group: Vec::new(),
            favorite: Vec::new(),
        }
    }
}

impl FavoriteSnapshot {
    pub(crate) fn new() -> Self {
        Self::default()
    }
    pub fn entries(&self) -> &[FavoriteRecord] {
        &self.favorite
    }
    pub fn groups(&self) -> &[FavoriteGroup] {
        &self.group
    }
    pub fn revision(&self) -> String {
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        // Typed values, rather than original whitespace/comments, define a change.
        for group in &self.group {
            group.id.hash(&mut hash);
            group.name.hash(&mut hash);
        }
        for record in &self.favorite {
            record.id.hash(&mut hash);
            record.name.hash(&mut hash);
            record.target.hash(&mut hash);
            record.group_id.hash(&mut hash);
            record.alias.hash(&mut hash);
            record.quick_key.hash(&mut hash);
        }
        format!("{}:{:016x}", self.revision, hash.finish())
    }

    pub fn get_id(&self, id: &str) -> Option<&FavoriteRecord> {
        self.favorite.iter().find(|record| record.id == id)
    }

    pub fn get_name(&self, name: &str) -> Result<&FavoriteRecord, FavoriteError> {
        let mut matches = self.favorite.iter().filter(|record| record.name == name);
        let first = matches
            .next()
            .ok_or_else(|| FavoriteError::NotFound { id: name.into() })?;
        if matches.next().is_some() {
            return Err(FavoriteError::Ambiguous { name: name.into() });
        }
        Ok(first)
    }

    pub(crate) fn validate(&self) -> Result<(), FavoriteError> {
        if self.version != 2 {
            return Err(FavoriteError::UnsupportedVersion {
                found: self.version.into(),
                supported: 2,
            });
        }
        if self.favorite.len() > MAX_FAVORITES {
            return Err(limit("favorites", MAX_FAVORITES));
        }
        if self.group.len() > MAX_FAVORITE_GROUPS {
            return Err(limit("groups", MAX_FAVORITE_GROUPS));
        }
        let mut group_ids = HashSet::new();
        let mut group_names = HashSet::new();
        for group in &self.group {
            validate_id(&group.id)?;
            validate_name("group", &group.name, MAX_FAVORITE_NAME_BYTES)?;
            if !group_ids.insert(group.id.as_str()) {
                return Err(invalid("group_id", "Duplicate group ID"));
            }
            if !group_names.insert(group.name.to_lowercase()) {
                return Err(invalid("group", "This group name is already assigned"));
            }
        }
        let mut ids = HashSet::new();
        let mut aliases = HashSet::new();
        let mut slots = HashSet::new();
        for record in &self.favorite {
            validate_id(&record.id)?;
            validate_name("name", &record.name, MAX_FAVORITE_NAME_BYTES)?;
            validate_target(&record.target)?;
            if !ids.insert(record.id.as_str()) {
                return Err(invalid("id", "Duplicate favorite ID"));
            }
            if record
                .group_id
                .as_deref()
                .is_some_and(|id| !group_ids.contains(id))
            {
                return Err(invalid("group_id", "The selected group no longer exists"));
            }
            if let Some(alias) = &record.alias {
                validate_name("alias", alias, MAX_FAVORITE_ALIAS_BYTES)?;
                if !aliases.insert(alias.to_lowercase()) {
                    return Err(invalid("alias", "This alias is already assigned"));
                }
            }
            if let Some(slot) = record.quick_key {
                if !(1..=9).contains(&slot) {
                    return Err(invalid("quick_key", "Choose a slot from 1 to 9"));
                }
                if !slots.insert(slot) {
                    return Err(invalid("quick_key", "This quick key is already assigned"));
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn validate_id(id: &str) -> Result<(), FavoriteError> {
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(invalid(
            "id",
            "Choose a nonempty opaque record ID (at most 128 bytes)",
        ));
    }
    Ok(())
}

fn validate_name(field: &str, value: &str, max: usize) -> Result<(), FavoriteError> {
    if value.len() > max {
        return Err(limit(field, max));
    }
    if value.trim().is_empty() || value.chars().any(char::is_control) {
        return Err(invalid(
            field,
            "Enter a nonempty name without control characters",
        ));
    }
    Ok(())
}

/// Exact local VPath components, including unpaired UTF-16 / non-UTF-8 bytes.
pub fn favorite_local_target(path: &VPath) -> FavoriteTarget {
    let segments = path
        .segments()
        .iter()
        .map(|name| match name.as_os_str().to_str() {
            Some(value) => FavoritePathSegment::Text {
                value: value.into(),
            },
            None => {
                let (encoding, hex) = helm_platform::native_names::encode(name.as_os_str());
                FavoritePathSegment::Native {
                    encoding: encoding.into(),
                    hex,
                }
            }
        })
        .collect();
    FavoriteTarget::Local { segments }
}

pub fn favorite_local_path(target: &FavoriteTarget) -> Result<VPath, FavoriteError> {
    let FavoriteTarget::Local { segments } = target else {
        return Err(invalid("target", "This favorite is not a local folder"));
    };
    let mut names = Vec::with_capacity(segments.len());
    for segment in segments {
        let name = match segment {
            FavoritePathSegment::Text { value } => std::ffi::OsString::from(value),
            FavoritePathSegment::Native { encoding, hex } => {
                helm_platform::native_names::decode(encoding, hex)
                    .map_err(|reason| invalid("target", reason))?
            }
        };
        let mut components = std::path::Path::new(&name).components();
        let component_is_exact = matches!(components.next(), Some(std::path::Component::Normal(component)) if component == name)
            && components.next().is_none();
        if !component_is_exact || name.to_string_lossy().contains('\0') {
            return Err(invalid(
                "target",
                "Folder components cannot contain separators, NUL, '.' or '..'",
            ));
        }
        names.push(VfsName::from(name));
    }
    Ok(VPath::from_segments(names))
}

pub(crate) fn validate_target(target: &FavoriteTarget) -> Result<(), FavoriteError> {
    let size = serde_json::to_vec(target)
        .map_err(|error| invalid("target", error.to_string()))?
        .len();
    if size > MAX_FAVORITE_TARGET_BYTES {
        return Err(limit("target", MAX_FAVORITE_TARGET_BYTES));
    }
    match target {
        FavoriteTarget::Local { .. } => {
            favorite_local_path(target)?;
        }
        FavoriteTarget::SavedConnection {
            connection_id,
            relative_path,
        } => {
            validate_id(connection_id)?;
            if relative_path.starts_with('/')
                || relative_path.contains(['\\', '\0'])
                || relative_path.chars().any(char::is_control)
                || (!relative_path.is_empty()
                    && relative_path
                        .split('/')
                        .any(|part| part.is_empty() || part == "." || part == ".."))
            {
                return Err(invalid(
                    "target",
                    "Use a connection-relative folder without traversal",
                ));
            }
        }
        FavoriteTarget::UnresolvedLegacy { path, reason } => {
            if path.is_empty() || reason.is_empty() {
                return Err(invalid(
                    "target",
                    "Keep the original path and its repair reason",
                ));
            }
        }
    }
    Ok(())
}

pub fn favorite_target_display(target: &FavoriteTarget) -> String {
    match target {
        FavoriteTarget::Local { .. } => favorite_local_path(target).map_or_else(
            |_| "Native path unavailable on this OS".into(),
            |path| path.display(),
        ),
        FavoriteTarget::SavedConnection {
            connection_id,
            relative_path,
        } => format!("connection:{connection_id}/{relative_path}"),
        FavoriteTarget::UnresolvedLegacy { path, .. } => path.clone(),
    }
}
