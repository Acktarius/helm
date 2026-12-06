//! Version 1 of managed.toml and managed.local.toml. The examples beside
//! Cargo.toml document the portable settings and this machine's path map.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use helm_api::{ManagedConfigEdit, ManagedRootMode};
use helm_platform::fs_no_follow::{self, OpenError};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

use super::{profiles, ManagedError};

pub const PORTABLE: &str = "managed.toml";
pub const LOCAL: &str = "managed.local.toml";
pub(super) const VERSION: u32 = 1;
pub(super) const CONFIG_LIMIT: usize = 256 * 1024;
pub(super) const DEFAULT_MAX_DAYS: u32 = 90;

pub(super) const BUILTIN: [(&str, Option<u32>); 5] = [
    ("tmp", Some(1)),
    ("scratch", Some(7)),
    ("worktree", Some(14)),
    ("evidence", Some(30)),
    ("cache", None),
];

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Documents {
    pub portable: Portable,
    pub local: Local,
}

impl Default for Documents {
    fn default() -> Self {
        Self {
            portable: Portable {
                version: VERSION,
                policy: Policy::default(),
                root: Vec::new(),
                kind: Vec::new(),
                pin: Vec::new(),
                profiles: Vec::new(),
                sessions: SessionRoots::default(),
            },
            local: Local {
                version: VERSION,
                paths: BTreeMap::new(),
                policy: LocalPolicy::default(),
            },
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Portable {
    version: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<String>,
    #[serde(default, skip_serializing_if = "SessionRoots::is_empty")]
    pub sessions: SessionRoots,
    #[serde(default)]
    pub policy: Policy,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub root: Vec<Root>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kind: Vec<Kind>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pin: Vec<Pin>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SessionRoots {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caches: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scratch: Option<String>,
}

impl SessionRoots {
    fn is_empty(&self) -> bool {
        self.root.is_none() && self.caches.is_none() && self.scratch.is_none()
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Local {
    version: u32,
    #[serde(default)]
    pub paths: BTreeMap<String, PathBuf>,
    #[serde(default, skip_serializing_if = "LocalPolicy::is_empty")]
    pub policy: LocalPolicy,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    pub max_retain_days: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub never_touch: Vec<String>,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            max_retain_days: DEFAULT_MAX_DAYS,
            never_touch: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LocalPolicy {
    #[serde(default)]
    pub never_touch: Vec<String>,
}

impl LocalPolicy {
    fn is_empty(&self) -> bool {
        self.never_touch.is_empty()
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Root {
    pub id: String,
    pub mode: ManagedRootMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retain_days: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quarantine_days: Option<u32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub auto_quarantine: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub auto_purge: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub low_free_space_bytes: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Kind {
    pub id: String,
    pub retain_days: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectiveRoot {
    pub id: String,
    pub mode: ManagedRootMode,
    pub path: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retain_days: Option<u32>,
    pub quarantine_days: Option<u32>,
    pub auto_quarantine: bool,
    pub auto_purge: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub low_free_space_bytes: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub roots: Vec<EffectiveRoot>,
    pub kinds: BTreeMap<String, Option<u32>>,
    pub max_retain_days: u32,
    pub never_touch: Vec<String>,
    pub profiles: Vec<String>,
    pub sessions: SessionRoots,
    #[serde(skip)]
    pub(super) profile_catalog: BTreeMap<String, profiles::Profile>,
}

impl Config {
    /// An unknown type has no policy. A known type such as Cache can have no expiry.
    pub(super) fn keep_days(
        &self,
        root: Option<&EffectiveRoot>,
        kind: &str,
    ) -> Option<Option<u32>> {
        let shared = *self.kinds.get(kind)?;
        let local = root
            .filter(|root| root.kind.as_deref() == Some(kind))
            .and_then(|root| root.retain_days);
        Some(local.or(shared))
    }
}

impl Documents {
    pub fn load(dir: &Path) -> Result<Self, ManagedError> {
        Self::read(dir).and_then(|(documents, _, _)| {
            documents.validate(dir)?;
            Ok(documents)
        })
    }

    pub(super) fn read(dir: &Path) -> Result<RawDocuments, ManagedError> {
        let defaults = Self::default();
        let portable_path = dir.join(PORTABLE);
        let local_path = dir.join(LOCAL);
        let portable = read_config(&portable_path)?;
        let local = read_config(&local_path)?;
        let docs = Self {
            portable: parse(&portable_path, portable.as_deref(), defaults.portable)?,
            local: parse(&local_path, local.as_deref(), defaults.local)?,
        };
        Ok((docs, portable, local))
    }

    pub fn validate(&self, dir: &Path) -> Result<Config, ManagedError> {
        let portable = dir.join(PORTABLE);
        let local = dir.join(LOCAL);
        for (file, version) in [
            (&portable, self.portable.version),
            (&local, self.local.version),
        ] {
            if version != VERSION {
                return Err(invalid(
                    file,
                    "version",
                    format!("version {version} is unsupported"),
                    "use version 1",
                ));
            }
        }
        let max_days = self.portable.policy.max_retain_days;
        if max_days == 0 {
            return Err(invalid(
                &portable,
                "policy.max_retain_days",
                "retention limit is zero",
                "enter a positive whole number of days",
            ));
        }
        let mut never_touch = Vec::new();
        let mut seen = BTreeSet::new();
        for (file, patterns) in [
            (&portable, &self.portable.policy.never_touch),
            (&local, &self.local.policy.never_touch),
        ] {
            for pattern in patterns {
                validate_never_touch(file, pattern)?;
                if seen.insert(pattern.to_lowercase()) {
                    never_touch.push(pattern.clone());
                }
            }
        }
        let mut kinds: BTreeMap<_, _> = BUILTIN
            .into_iter()
            .map(|(id, days)| (id.to_owned(), days))
            .collect();
        let mut kind_ids = BTreeSet::new();
        for kind in &self.portable.kind {
            check_id(&portable, "kind.id", &kind.id, &mut kind_ids)?;
            if (kind.id == "cache") != kind.retain_days.is_none() {
                return Err(invalid(
                    &portable,
                    "kind.retain_days",
                    format!("invalid lifetime for {:?}", kind.id),
                    "leave it out for cache and enter a number of days for other types",
                ));
            }
            kinds.insert(kind.id.clone(), kind.retain_days);
        }
        for (id, days) in &kinds {
            if days.is_some_and(|days| days == 0 || days > max_days) {
                return Err(invalid(
                    &portable,
                    "kind.retain_days / policy.max_retain_days",
                    format!("the lifetime for {id:?} is outside 1 through {max_days} days"),
                    "adjust the type lifetime or increase the retention limit",
                ));
            }
        }
        let mut root_ids = BTreeSet::new();
        let mut roots: Vec<EffectiveRoot> = Vec::new();
        for root in &self.portable.root {
            check_id(&portable, "root.id", &root.id, &mut root_ids)?;
            if let Some(kind) = &root.kind {
                if !kinds.contains_key(kind) {
                    return Err(invalid(
                        &portable,
                        &format!("root.{}.kind", root.id),
                        format!("unknown folder type {kind:?}"),
                        "choose a type listed in Managed Folders settings",
                    ));
                }
            }
            if let Some(days) = root.retain_days {
                let keep_setting = format!("root.{}.retain_days", root.id);
                if root
                    .kind
                    .as_ref()
                    .and_then(|kind| kinds.get(kind))
                    .is_none_or(Option::is_none)
                {
                    return Err(invalid(
                        &portable,
                        &keep_setting,
                        "this folder type has no keep time",
                        "reset Keep for to the type default, or choose a type with a keep time",
                    ));
                }
                if days == 0 || days > max_days {
                    return Err(invalid(
                        &portable,
                        &keep_setting,
                        "the keep time is outside the allowed range",
                        format!("enter a whole number from 1 through {max_days} days"),
                    ));
                }
            }
            let setting = format!("paths.{}", root.id);
            let path = self
                .local
                .paths
                .get(&root.id)
                .map(|p| canonical_folder(p, &local, &setting))
                .transpose()?;
            if let Some(path) = &path {
                if path.parent().is_none() || super::is_volume_root(path) {
                    return Err(invalid(
                        &local,
                        &setting,
                        "a volume root cannot be managed",
                        "choose a folder inside the volume",
                    ));
                }
                for existing in &roots {
                    if existing
                        .path
                        .as_ref()
                        .is_some_and(|other| other.starts_with(path) || path.starts_with(other))
                    {
                        return Err(invalid(
                            &local,
                            &setting,
                            format!(
                                "managed locations {:?} and {:?} overlap",
                                root.id, existing.id
                            ),
                            "choose a folder outside the other managed location",
                        ));
                    }
                }
            }
            if root.auto_purge && root.quarantine_days.is_none() {
                return Err(invalid(
                    &portable,
                    &format!("root.{}.auto_purge", root.id),
                    "automatic deletion requires a quarantine keep period",
                    format!(
                        "set root.{}.quarantine_days first, or turn auto_purge off",
                        root.id
                    ),
                ));
            }
            if root.low_free_space_bytes == Some(0) {
                return Err(invalid(
                    &portable,
                    &format!("root.{}.low_free_space_bytes", root.id),
                    "low free space threshold is zero",
                    "enter a positive size such as 10G, 500M, or bytes, or unset",
                ));
            }
            roots.push(EffectiveRoot {
                id: root.id.clone(),
                mode: root.mode,
                path,
                kind: root.kind.clone(),
                retain_days: root.retain_days,
                quarantine_days: root.quarantine_days,
                auto_quarantine: root.auto_quarantine,
                auto_purge: root.auto_purge,
                low_free_space_bytes: root.low_free_space_bytes,
            });
        }
        for id in self.local.paths.keys() {
            if !root_ids.contains(id.as_str()) {
                return Err(invalid(
                    &local,
                    &format!("paths.{id}"),
                    "the managed location has no matching id",
                    "add that id to managed.toml or remove this path",
                ));
            }
        }
        let mut pins = BTreeSet::new();
        for pin in &self.portable.pin {
            if !is_absolute_pin(&pin.path)
                || !pins.insert(&pin.path)
                || pin.identity.as_ref().is_some_and(String::is_empty)
            {
                return Err(invalid(
                    &portable,
                    "pin",
                    "a pin has a relative path, duplicate path or empty identity",
                    "use one pin per absolute folder path and omit unavailable identities",
                ));
            }
        }
        for (setting, id) in [
            ("sessions.root", &self.portable.sessions.root),
            ("sessions.caches", &self.portable.sessions.caches),
            ("sessions.scratch", &self.portable.sessions.scratch),
        ] {
            let Some(id) = id else { continue };
            let root = roots
                .iter()
                .find(|root| root.id == *id)
                .ok_or_else(|| missing(&portable, setting, id))?;
            if setting == "sessions.root" && root.mode != ManagedRootMode::Allocate {
                return Err(invalid(
                    &portable, setting, format!("location {id:?} must use allocate mode"),
                    "choose an allocate location or change its mode with helm-cli managed config set",
                ));
            }
        }
        let profile_catalog = profiles::load(dir)?;
        let mut active = BTreeSet::new();
        for id in &self.portable.profiles {
            check_id(&portable, "profiles", id, &mut active)?;
            if !profile_catalog.contains_key(id) {
                return Err(invalid(
                    &portable,
                    "profiles",
                    format!("unknown tool profile {id:?}"),
                    "use helm-cli managed profiles list to check profile ids",
                ));
            }
        }
        Ok(Config {
            roots,
            kinds,
            max_retain_days: max_days,
            never_touch,
            profiles: self.portable.profiles.clone(),
            sessions: self.portable.sessions.clone(),
            profile_catalog,
        })
    }

    pub(super) fn edit(
        &mut self,
        dir: &Path,
        config: &Config,
        edit: ManagedConfigEdit,
    ) -> Result<(), ManagedError> {
        let portable = dir.join(PORTABLE);
        let local = dir.join(LOCAL);
        match edit {
            ManagedConfigEdit::AddLocation { draft } => {
                let path = canonical_folder(
                    Path::new(&draft.path),
                    &local,
                    &format!("paths.{}", draft.id),
                )?;
                self.local.paths.insert(draft.id.clone(), path);
                self.portable.root.push(Root {
                    id: draft.id,
                    mode: draft.mode,
                    kind: draft.kind,
                    retain_days: draft.retain_days,
                    quarantine_days: None,
                    auto_quarantine: false,
                    auto_purge: false,
                    low_free_space_bytes: None,
                });
            }
            ManagedConfigEdit::AddRoot { id, mode, path } => {
                if let Some(path) = path {
                    let canonical =
                        canonical_folder(Path::new(&path), &local, &format!("paths.{id}"))?;
                    self.local.paths.insert(id.clone(), canonical);
                }
                self.portable.root.push(Root {
                    id,
                    mode,
                    kind: None,
                    retain_days: None,
                    quarantine_days: None,
                    auto_quarantine: false,
                    auto_purge: false,
                    low_free_space_bytes: None,
                });
            }
            ManagedConfigEdit::RemoveRoot { id } => {
                let index = self
                    .portable
                    .root
                    .iter()
                    .position(|root| root.id == id)
                    .ok_or_else(|| missing(&portable, "root.id", &id))?;
                self.portable.root.remove(index);
                self.local.paths.remove(&id);
            }
            ManagedConfigEdit::AddKind { id, retain_days } => {
                self.portable.kind.push(Kind { id, retain_days })
            }
            ManagedConfigEdit::RemoveKind { id } => {
                let index = self
                    .portable
                    .kind
                    .iter()
                    .position(|kind| kind.id == id)
                    .ok_or_else(|| missing(&portable, "kind.id", &id))?;
                self.portable.kind.remove(index);
            }
            ManagedConfigEdit::SetProfile { id, active } => {
                if !config.profile_catalog.contains_key(&id) {
                    return Err(invalid(
                        &portable,
                        "profiles",
                        format!("unknown tool profile {id:?}"),
                        "run helm-cli managed profiles list to check profile ids",
                    ));
                }
                if active {
                    if !self.portable.profiles.contains(&id) {
                        self.portable.profiles.push(id);
                    }
                } else {
                    self.portable.profiles.retain(|entry| entry != &id);
                }
            }
            ManagedConfigEdit::Reset { setting } => {
                let parts: Vec<_> = setting.split('.').collect();
                let value = match parts.as_slice() {
                    ["policy", "max_retain_days"] => DEFAULT_MAX_DAYS.to_string(),
                    ["root", _, "mode"] => "observe".into(),
                    ["root", _, "auto_quarantine" | "auto_purge"] => "false".into(),
                    ["root", _, "quarantine_days" | "low_free_space_bytes"]
                    | ["root", _, "kind" | "retain_days"]
                    | ["paths", _]
                    | ["sessions", "root" | "caches" | "scratch"] => "unset".into(),
                    ["kind", id, "retain_days"]
                        if BUILTIN.iter().any(|(builtin, _)| builtin == id) =>
                    {
                        self.portable.kind.retain(|kind| kind.id != *id);
                        return Ok(());
                    }
                    ["profiles"] => {
                        self.portable.profiles.clear();
                        return Ok(());
                    }
                    ["policy", "never_touch"] => {
                        self.portable.policy.never_touch.clear();
                        return Ok(());
                    }
                    ["local", "policy", "never_touch"] => {
                        self.local.policy.never_touch.clear();
                        return Ok(());
                    }
                    _ => {
                        return Err(invalid(
                            &portable,
                            &setting,
                            "this setting has no default",
                            "choose a value or remove the entry",
                        ))
                    }
                };
                return self.edit(dir, config, ManagedConfigEdit::Set { setting, value });
            }
            ManagedConfigEdit::Set { setting, value } => {
                let parts: Vec<_> = setting.split('.').collect();
                match parts.as_slice() {
                    ["policy", "never_touch"] | ["local", "policy", "never_touch"] => {
                        let (patterns, file) = if parts[0] == "local" {
                            (&mut self.local.policy.never_touch, &local)
                        } else {
                            (&mut self.portable.policy.never_touch, &portable)
                        };
                        *patterns = serde_json::from_str(&value).map_err(|error| {
                            invalid(
                                file,
                                &setting,
                                format!("could not read the folder name patterns: {error}"),
                                "enter a JSON array containing one string per pattern",
                            )
                        })?;
                    }
                    ["policy", "max_retain_days"] => {
                        self.portable.policy.max_retain_days = days(&portable, &setting, &value)?
                    }
                    ["root", id, "mode"] => {
                        let root = self
                            .portable
                            .root
                            .iter_mut()
                            .find(|root| root.id == *id)
                            .ok_or_else(|| missing(&portable, &setting, id))?;
                        root.mode = match value.as_str() {
                            "allocate" => ManagedRootMode::Allocate,
                            "observe" => ManagedRootMode::Observe,
                            _ => {
                                return Err(invalid(
                                    &portable,
                                    &setting,
                                    "unknown managed location mode",
                                    "use observe or allocate",
                                ))
                            }
                        };
                    }
                    ["root", id, "quarantine_days"] => {
                        let root = self
                            .portable
                            .root
                            .iter_mut()
                            .find(|root| root.id == *id)
                            .ok_or_else(|| missing(&portable, &setting, id))?;
                        root.quarantine_days = if value == "unset" {
                            None
                        } else {
                            Some(value.parse().map_err(|_| {
                                invalid(
                                    &portable,
                                    &setting,
                                    "the quarantine duration is invalid",
                                    "enter a whole number of days including zero, or unset",
                                )
                            })?)
                        };
                    }
                    ["root", id, field @ ("auto_quarantine" | "auto_purge")] => {
                        let root = self
                            .portable
                            .root
                            .iter_mut()
                            .find(|root| root.id == *id)
                            .ok_or_else(|| missing(&portable, &setting, id))?;
                        let enabled = parse_bool(&portable, &setting, &value)?;
                        if *field == "auto_quarantine" {
                            root.auto_quarantine = enabled;
                        } else {
                            root.auto_purge = enabled;
                        }
                    }
                    ["root", id, "low_free_space_bytes"] => {
                        let root = self
                            .portable
                            .root
                            .iter_mut()
                            .find(|root| root.id == *id)
                            .ok_or_else(|| missing(&portable, &setting, id))?;
                        root.low_free_space_bytes = if value.eq_ignore_ascii_case("unset") {
                            None
                        } else {
                            Some(parse_byte_threshold(&portable, &setting, &value)?)
                        };
                    }
                    ["root", id, field @ ("kind" | "retain_days")] => {
                        let root = self
                            .portable
                            .root
                            .iter_mut()
                            .find(|root| root.id == *id)
                            .ok_or_else(|| missing(&portable, &setting, id))?;
                        if *field == "kind" {
                            root.kind = (value != "unset").then_some(value);
                            if root.kind.is_none() {
                                root.retain_days = None;
                            }
                        } else {
                            root.retain_days = if value == "unset" {
                                None
                            } else {
                                Some(days(&portable, &setting, &value)?)
                            };
                        }
                    }
                    ["sessions", key @ ("root" | "caches" | "scratch")] => {
                        let target = match *key {
                            "root" => &mut self.portable.sessions.root,
                            "caches" => &mut self.portable.sessions.caches,
                            _ => &mut self.portable.sessions.scratch,
                        };
                        *target = (value != "unset").then_some(value);
                    }
                    ["paths", id] => {
                        if !self.portable.root.iter().any(|root| root.id == *id) {
                            return Err(missing(&local, &setting, id));
                        }
                        if value == "unset" {
                            self.local.paths.remove(*id);
                        } else {
                            let path = canonical_folder(Path::new(&value), &local, &setting)?;
                            self.local.paths.insert((*id).to_owned(), path);
                        }
                    }
                    ["kind", id, "retain_days"] => {
                        if !BUILTIN.iter().any(|(builtin, _)| builtin == id)
                            && !self.portable.kind.iter().any(|kind| kind.id == *id)
                        {
                            return Err(missing(&portable, &setting, id));
                        }
                        let retain_days = if value == "none" {
                            None
                        } else {
                            Some(days(&portable, &setting, &value)?)
                        };
                        self.portable.kind.retain(|kind| kind.id != *id);
                        self.portable.kind.push(Kind {
                            id: (*id).into(),
                            retain_days,
                        });
                    }
                    _ => {
                        return Err(invalid(
                            &portable,
                            &setting,
                            "unknown setting",
                            "run helm-cli managed describe --json for supported settings",
                        ))
                    }
                }
            }
        }
        Ok(())
    }
}

pub(super) fn validate_never_touch(file: &Path, pattern: &str) -> Result<(), ManagedError> {
    if pattern.trim().is_empty() || pattern.contains(['/', '\\']) {
        return Err(invalid(
            file,
            "policy.never_touch",
            format!("invalid folder name pattern {pattern:?}"),
            "enter a nonblank folder name pattern without path separators",
        ));
    }
    Ok(())
}

// Pins live in the portable file. A path from another operating system
// remains stored but can never match a folder on this machine.
fn is_absolute_pin(path: &Path) -> bool {
    let text = path.to_string_lossy();
    let bytes = text.as_bytes();
    path.is_absolute()
        || text.starts_with('/')
        || text.starts_with(r"\\")
        || matches!(bytes, [drive, b':', b'\\' | b'/', ..] if drive.is_ascii_alphabetic())
}

pub(super) fn canonical_folder(
    path: &Path,
    file: &Path,
    setting: &str,
) -> Result<PathBuf, ManagedError> {
    let bad_path = |problem| {
        invalid(
            file,
            setting,
            problem,
            "choose an absolute path to an existing folder reached without links",
        )
    };
    if !path.is_absolute()
        || path
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
    {
        return Err(bad_path(format!(
            "{} is relative or contains '..'",
            path.display()
        )));
    }
    for ancestor in path
        .ancestors()
        .filter(|ancestor| ancestor.parent().is_some())
    {
        let (metadata, link) = fs_no_follow::metadata(ancestor).map_err(|error| {
            bad_path(format!("cannot inspect {} ({error})", ancestor.display()))
        })?;
        if link || !metadata.is_dir() {
            return Err(bad_path(format!(
                "{} is a link or is not a folder",
                ancestor.display()
            )));
        }
    }
    #[cfg(windows)]
    let canonical = dunce::canonicalize(path);
    #[cfg(not(windows))]
    let canonical = std::fs::canonicalize(path);
    canonical.map_err(|error| bad_path(format!("cannot resolve {} ({error})", path.display())))
}

pub(super) fn invalid(
    file: &Path,
    setting: &str,
    problem: impl Into<String>,
    fix: impl Into<String>,
) -> ManagedError {
    ManagedError::Setting {
        file: file.into(),
        setting: setting.into(),
        problem: problem.into(),
        fix: fix.into(),
    }
}

fn missing(file: &Path, setting: &str, id: &str) -> ManagedError {
    invalid(
        file,
        setting,
        format!("id {id:?} does not exist"),
        "run helm-cli managed config show to check the ids",
    )
}

fn days(file: &Path, setting: &str, value: &str) -> Result<u32, ManagedError> {
    value.parse().map_err(|_| {
        invalid(
            file,
            setting,
            format!("{value:?} is not a number of days"),
            "enter a positive whole number",
        )
    })
}

fn parse_bool(file: &Path, setting: &str, value: &str) -> Result<bool, ManagedError> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "on" | "yes" => Ok(true),
        "false" | "off" | "no" => Ok(false),
        _ => Err(invalid(
            file,
            setting,
            format!("{value:?} is not a boolean value"),
            "enter true or false",
        )),
    }
}

fn parse_byte_threshold(file: &Path, setting: &str, value: &str) -> Result<u64, ManagedError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(invalid(
            file,
            setting,
            "low free space threshold is empty",
            "enter a positive size such as 10G, 500M, or bytes, or unset",
        ));
    }
    let split = trimmed
        .find(|ch: char| !ch.is_ascii_digit())
        .unwrap_or(trimmed.len());
    let (digits, unit) = trimmed.split_at(split);
    let count: u64 = digits.parse().map_err(|_| {
        invalid(
            file,
            setting,
            format!("{value:?} is not a valid byte size"),
            "enter a positive whole number optionally followed by K, M, G, or T (or unset)",
        )
    })?;
    let multiplier: u64 = match unit.trim().to_ascii_uppercase().as_str() {
        "" | "B" => 1,
        "K" | "KB" | "KIB" => 1024,
        "M" | "MB" | "MIB" => 1024 * 1024,
        "G" | "GB" | "GIB" => 1024 * 1024 * 1024,
        "T" | "TB" | "TIB" => 1024 * 1024 * 1024 * 1024,
        _ => {
            return Err(invalid(
                file,
                setting,
                format!("unknown size unit in {value:?}"),
                "use bytes or a suffix like K, M, G, or T (for example 10G)",
            ))
        }
    };
    let bytes = count.checked_mul(multiplier).ok_or_else(|| {
        invalid(
            file,
            setting,
            format!("{value:?} is too large"),
            "enter a smaller threshold",
        )
    })?;
    if bytes == 0 {
        return Err(invalid(
            file,
            setting,
            "low free space threshold is zero",
            "enter a positive size such as 10G, 500M, or bytes, or unset",
        ));
    }
    Ok(bytes)
}

pub(super) fn check_id<'a>(
    file: &Path,
    setting: &str,
    id: &'a str,
    seen: &mut BTreeSet<&'a str>,
) -> Result<(), ManagedError> {
    if id.is_empty()
        || id.len() > 64
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        || !seen.insert(id)
    {
        return Err(invalid(
            file,
            setting,
            format!("{id:?} is invalid or duplicated"),
            "use a unique id of 1–64 ASCII letters, numbers, hyphens or underscores",
        ));
    }
    Ok(())
}

pub(super) type RawDocuments = (Documents, Option<Vec<u8>>, Option<Vec<u8>>);

pub(super) fn read_config(file: &Path) -> Result<Option<Vec<u8>>, ManagedError> {
    let handle = match fs_no_follow::open_regular_file(file) {
        Ok(handle) => handle,
        Err(OpenError::Io(error)) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(invalid(
                file,
                "configuration",
                error.to_string(),
                "use a readable regular file",
            ))
        }
    };
    let mut bytes = Vec::new();
    handle
        .take(CONFIG_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| {
            invalid(
                file,
                "configuration",
                error.to_string(),
                "check file access and try again",
            )
        })?;
    if bytes.len() > CONFIG_LIMIT {
        return Err(invalid(
            file,
            "configuration",
            "file exceeds 256 KiB",
            "remove unused configuration entries",
        ));
    }
    Ok(Some(bytes))
}

fn parse<T: DeserializeOwned>(
    file: &Path,
    bytes: Option<&[u8]>,
    default: T,
) -> Result<T, ManagedError> {
    let Some(bytes) = bytes else {
        return Ok(default);
    };
    parse_toml(file, bytes)
}

pub(super) fn parse_toml<T: DeserializeOwned>(
    file: &Path,
    bytes: &[u8],
) -> Result<T, ManagedError> {
    let text = std::str::from_utf8(bytes).map_err(|error| {
        invalid(
            file,
            "configuration",
            error.to_string(),
            "save the file as UTF-8",
        )
    })?;
    toml::from_str(text).map_err(|error| {
        invalid(
            file,
            "configuration",
            error.to_string(),
            "correct the setting shown and run helm-cli managed config validate",
        )
    })
}
