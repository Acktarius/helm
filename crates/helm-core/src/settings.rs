//! User settings store (versioned TOML under the platform data dir).
//!
//! A file the user can read and hand-edit is the point; the schema lives
//! here, next to the loader. A missing file is NOT an error — it yields
//! [`Settings::default`]. Malformed TOML, an unknown `version`, or a field
//! of the wrong type fails fast naming the offending key; fields that are
//! absent take their defaults, so a future v2 can add fields without a
//! migration. A file with no `version` key parses as the current schema
//! version — deliberate: missing fields take defaults, and `version` is
//! just another field.
//!
//! # Schema (v1)
//! ```toml
//! version = 1
//! [ui]
//! theme = "system"          # system | dark | light | night-helm
//! first_run_seen = false
//! ```
//!
//! Default path: [`default_path`] (`data_dir()/settings.toml` — the same
//! root `connections.toml` uses). Tests and callers may inject any path via
//! [`SettingsStore::at`]. Saves are atomic: temp file + rename, so a crash
//! mid-save leaves the old complete file or the new one, never a partial.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Schema version this build reads and writes.
pub const SCHEMA_VERSION: u32 = 1;

/// Errors from the settings store — fallible paths never panic.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SettingsError {
    /// The file isn't valid TOML for the settings schema, or a field has
    /// the wrong type — the parse detail names the offending key.
    #[error("settings file `{path}` could not be parsed: {reason}")]
    Syntax {
        /// The file that failed to parse.
        path: String,
        /// Human-readable parse detail (names the offending key/line).
        reason: String,
    },
    /// The file declares a schema version this build doesn't understand.
    #[error("settings file declares unsupported version {found} (this build supports version {supported})")]
    UnsupportedVersion {
        /// The version read from the file.
        found: u64,
        /// The version this build supports ([`SCHEMA_VERSION`]).
        supported: u32,
    },
    /// `ui.theme` names a value outside the schema's set.
    #[error(
        "invalid theme `{theme}` for key `ui.theme` (expected system | dark | light | night-helm)"
    )]
    UnknownTheme {
        /// The unrecognized theme string from the file.
        theme: String,
    },
    /// Reading or writing the settings file (or resolving its default path)
    /// failed for an I/O reason other than "file missing" on load.
    #[error("settings store I/O error at `{path}`: {reason}")]
    Io {
        /// The path that failed.
        path: String,
        /// Human-readable I/O detail.
        reason: String,
    },
}

/// Theme selection for the desktop shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeChoice {
    /// Follow the OS light/dark preference.
    System,
    /// Always dark.
    Dark,
    /// Always light.
    Light,
    /// Helm's signature near-black theme.
    NightHelm,
}

impl ThemeChoice {
    /// TOML form of this theme.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
            Self::NightHelm => "night-helm",
        }
    }

    /// Parse a theme string. Unknown values are rejected.
    pub fn parse(raw: &str) -> Result<Self, SettingsError> {
        match raw {
            "system" => Ok(Self::System),
            "dark" => Ok(Self::Dark),
            "light" => Ok(Self::Light),
            "night-helm" => Ok(Self::NightHelm),
            other => Err(SettingsError::UnknownTheme {
                theme: other.to_owned(),
            }),
        }
    }

    /// The next theme in `ui.theme_cycle`'s cycle: system → dark → light →
    /// night-helm → system.
    pub fn next(self) -> Self {
        match self {
            Self::System => Self::Dark,
            Self::Dark => Self::Light,
            Self::Light => Self::NightHelm,
            Self::NightHelm => Self::System,
        }
    }
}

/// `[ui]` section: presentation and first-run state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiSettings {
    /// Theme selection; default `system`.
    pub theme: ThemeChoice,
    /// Set once the first-run keymap intro has been dismissed.
    pub first_run_seen: bool,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            first_run_seen: false,
        }
    }
}

/// Typed user settings (schema v1). `version` is a schema constant
/// ([`SCHEMA_VERSION`]), not runtime state: saving always writes it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// `[ui]` section.
    pub ui: UiSettings,
}

/// Durable TOML store for [`Settings`].
#[derive(Debug, Clone)]
pub struct SettingsStore {
    path: PathBuf,
}

/// Default on-disk path: `<data_dir>/settings.toml`.
pub fn default_path() -> Result<PathBuf, SettingsError> {
    let dir = helm_platform::paths::data_dir().map_err(|e| SettingsError::Io {
        path: "<platform data dir>".to_owned(),
        reason: e.to_string(),
    })?;
    Ok(dir.join("settings.toml"))
}

impl SettingsStore {
    /// Store backed by an injectable path (tests, custom locations).
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Store at [`default_path`].
    pub fn open_default() -> Result<Self, SettingsError> {
        Ok(Self::at(default_path()?))
    }

    /// Path this store reads and writes.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load settings. A missing file yields [`Settings::default`]; a
    /// malformed or wrong-version file fails fast.
    pub fn load(&self) -> Result<Settings, SettingsError> {
        let raw = match std::fs::read_to_string(&self.path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Settings::default());
            }
            Err(e) => {
                return Err(SettingsError::Io {
                    path: self.path.display().to_string(),
                    reason: e.to_string(),
                });
            }
        };
        parse_settings_toml(&self.path, &raw)
    }

    /// Persist settings atomically: write a temp file next to the target,
    /// then rename it over. A crash mid-save leaves the old complete file
    /// or the new one, never a partial.
    pub fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| SettingsError::Io {
                    path: parent.display().to_string(),
                    reason: e.to_string(),
                })?;
            }
        }

        let doc = RawSettingsDocOut {
            version: SCHEMA_VERSION,
            ui: RawUiSettingsOut {
                theme: settings.ui.theme.as_str(),
                first_run_seen: settings.ui.first_run_seen,
            },
        };
        let body = toml::to_string_pretty(&doc).map_err(|e| SettingsError::Syntax {
            path: self.path.display().to_string(),
            reason: e.to_string(),
        })?;

        let tmp = self.temp_path();
        std::fs::write(&tmp, body).map_err(|e| SettingsError::Io {
            path: tmp.display().to_string(),
            reason: e.to_string(),
        })?;
        std::fs::rename(&tmp, &self.path).map_err(|e| SettingsError::Io {
            path: self.path.display().to_string(),
            reason: e.to_string(),
        })
    }

    /// Temp sibling the atomic save writes before renaming over the target.
    fn temp_path(&self) -> PathBuf {
        let mut name = self
            .path
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_default();
        name.push(".tmp");
        self.path.with_file_name(name)
    }
}

#[derive(Debug, Deserialize)]
struct RawSettingsDoc {
    #[serde(default = "default_version")]
    version: u64,
    #[serde(default)]
    ui: RawUiSettings,
}

fn default_version() -> u64 {
    u64::from(SCHEMA_VERSION)
}

#[derive(Debug, Default, Deserialize)]
struct RawUiSettings {
    #[serde(default)]
    theme: Option<String>,
    #[serde(default)]
    first_run_seen: Option<bool>,
}

/// Serialization writes every field — the file is meant to be hand-edited,
/// so defaults are spelled out, never omitted.
#[derive(Debug, Serialize)]
struct RawSettingsDocOut<'a> {
    version: u32,
    ui: RawUiSettingsOut<'a>,
}

#[derive(Debug, Serialize)]
struct RawUiSettingsOut<'a> {
    theme: &'a str,
    first_run_seen: bool,
}

fn parse_settings_toml(path: &Path, source: &str) -> Result<Settings, SettingsError> {
    let doc: RawSettingsDoc = toml::from_str(source).map_err(|e| SettingsError::Syntax {
        path: path.display().to_string(),
        reason: e.to_string(),
    })?;

    if doc.version != u64::from(SCHEMA_VERSION) {
        return Err(SettingsError::UnsupportedVersion {
            found: doc.version,
            supported: SCHEMA_VERSION,
        });
    }

    let theme = match doc.ui.theme {
        Some(raw) => ThemeChoice::parse(&raw)?,
        None => ThemeChoice::System,
    };

    Ok(Settings {
        ui: UiSettings {
            theme,
            first_run_seen: doc.ui.first_run_seen.unwrap_or(false),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_loads_defaults() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = SettingsStore::at(dir.path().join("settings.toml"));
        let settings = store.load().expect("missing file yields defaults");
        assert_eq!(settings, Settings::default());
        assert_eq!(settings.ui.theme, ThemeChoice::System);
        assert!(!settings.ui.first_run_seen);
    }

    fn store_with(body: &str) -> (tempfile::TempDir, SettingsStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, body).expect("write fixture");
        (dir, SettingsStore::at(path))
    }

    #[test]
    fn malformed_toml_fails_naming_file_and_problem() {
        let (_dir, store) = store_with("this is not [ valid toml");
        let err = store.load().expect_err("malformed TOML must fail loud");
        match err {
            SettingsError::Syntax { path, reason } => {
                assert!(
                    path.ends_with("settings.toml"),
                    "error must name the file, got `{path}`"
                );
                assert!(
                    !reason.is_empty(),
                    "error must carry the parse problem, got `{reason}`"
                );
            }
            other => panic!("expected SettingsError::Syntax, got {other:?}"),
        }
    }

    #[test]
    fn unknown_version_fails_stating_supported_version() {
        let (_dir, store) = store_with("version = 99\n[ui]\ntheme = \"dark\"\n");
        let err = store.load().expect_err("unknown version must fail");
        match err {
            SettingsError::UnsupportedVersion { found, supported } => {
                assert_eq!(found, 99);
                assert_eq!(supported, SCHEMA_VERSION);
            }
            other => panic!("expected SettingsError::UnsupportedVersion, got {other:?}"),
        }
        assert!(
            err.to_string().contains(&SCHEMA_VERSION.to_string()),
            "message must state the supported version, got: {err}"
        );
    }

    #[test]
    fn wrong_field_type_fails_naming_the_key() {
        let (_dir, store) = store_with("version = 1\n[ui]\nfirst_run_seen = \"yes\"\n");
        let err = store.load().expect_err("wrong field type must fail");
        assert!(
            matches!(err, SettingsError::Syntax { .. }),
            "expected SettingsError::Syntax, got {err:?}"
        );
        assert!(
            err.to_string().contains("first_run_seen"),
            "error must name the offending key, got: {err}"
        );
    }

    #[test]
    fn unknown_theme_value_fails_naming_key_and_value() {
        let (_dir, store) = store_with("version = 1\n[ui]\ntheme = \"neon\"\n");
        let err = store.load().expect_err("unknown theme must fail");
        match &err {
            SettingsError::UnknownTheme { theme } => assert_eq!(theme, "neon"),
            other => panic!("expected SettingsError::UnknownTheme, got {other:?}"),
        }
        assert!(
            err.to_string().contains("ui.theme"),
            "error must name the offending key, got: {err}"
        );
    }

    #[test]
    fn missing_fields_take_defaults() {
        let (_dir, store) = store_with("version = 1\n[ui]\ntheme = \"dark\"\n");
        let settings = store.load().expect("missing fields are not an error");
        assert_eq!(settings.ui.theme, ThemeChoice::Dark);
        assert!(
            !settings.ui.first_run_seen,
            "absent first_run_seen takes its default"
        );
    }

    #[test]
    fn missing_ui_section_takes_all_defaults() {
        let (_dir, store) = store_with("version = 1\n");
        let settings = store.load().expect("absent [ui] section takes defaults");
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn round_trip_save_and_load_preserves_values() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = SettingsStore::at(dir.path().join("settings.toml"));
        let settings = Settings {
            ui: UiSettings {
                theme: ThemeChoice::NightHelm,
                first_run_seen: true,
            },
        };
        store.save(&settings).expect("save");
        assert_eq!(store.load().expect("load"), settings);
    }

    #[test]
    fn first_save_creates_file_with_version_and_all_fields() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("nested").join("settings.toml");
        let store = SettingsStore::at(&path);
        // Only first_run_seen changed; theme stays at its default — the spec's
        // "first run writes defaults on first save" scenario requires the
        // untouched field to still land in the file.
        store
            .save(&Settings {
                ui: UiSettings {
                    first_run_seen: true,
                    ..UiSettings::default()
                },
            })
            .expect("save");

        let on_disk = std::fs::read_to_string(&path).expect("read saved file");
        assert!(
            on_disk.contains("version = 1"),
            "saved file must carry the schema version, got:\n{on_disk}"
        );
        assert!(
            on_disk.contains("theme = \"system\""),
            "untouched fields must be written at their defaults, got:\n{on_disk}"
        );
        assert!(on_disk.contains("first_run_seen = true"), "got:\n{on_disk}");
    }

    #[test]
    fn save_is_atomic_no_temp_file_left_behind() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = SettingsStore::at(dir.path().join("settings.toml"));
        store.save(&Settings::default()).expect("save");

        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .expect("read dir")
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name() != "settings.toml")
            .collect();
        assert!(
            leftovers.is_empty(),
            "a completed save must leave no temp files, got: {leftovers:?}"
        );
        // The landed file is a complete document, not a partial write.
        assert_eq!(
            store.load().expect("saved file parses fully"),
            Settings::default()
        );
    }

    #[test]
    fn stale_temp_file_from_interrupted_save_does_not_break_load_or_save() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("settings.toml");
        let store = SettingsStore::at(&path);
        store
            .save(&Settings {
                ui: UiSettings {
                    theme: ThemeChoice::Dark,
                    first_run_seen: false,
                },
            })
            .expect("initial save");
        // Simulate a crash mid-save: a truncated temp file left behind.
        std::fs::write(dir.path().join("settings.toml.tmp"), "version = [")
            .expect("write stale tmp");

        assert_eq!(
            store.load().expect("load ignores stale temp file").ui.theme,
            ThemeChoice::Dark,
            "the last complete file survives an interrupted save"
        );
        store
            .save(&Settings::default())
            .expect("save over stale tmp");
        assert_eq!(store.load().expect("load"), Settings::default());
    }

    /// `ui.theme_cycle`'s selection rule (phase-7 task 4.1): system → dark →
    /// light → night-helm → system. Every transition is asserted on the exact
    /// value only the correct step produces, so a reordered or skipping cycle
    /// fails here.
    #[test]
    fn theme_choice_next_walks_the_full_cycle_and_wraps() {
        assert_eq!(ThemeChoice::System.next(), ThemeChoice::Dark);
        assert_eq!(ThemeChoice::Dark.next(), ThemeChoice::Light);
        assert_eq!(ThemeChoice::Light.next(), ThemeChoice::NightHelm);
        assert_eq!(ThemeChoice::NightHelm.next(), ThemeChoice::System);
    }

    #[test]
    fn default_path_ends_with_settings_toml() {
        let path = default_path().expect("data_dir resolves on CI/dev hosts");
        assert_eq!(
            path.file_name().and_then(|s| s.to_str()),
            Some("settings.toml")
        );
    }
}
