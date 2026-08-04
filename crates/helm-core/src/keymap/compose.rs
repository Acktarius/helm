//! Full keymap layer composition (Task 2.2): default -> preset -> terminal
//! variant -> user overrides, each later layer's binding winning a tie via
//! [`Keymap::layered`] (Task 4.4), with the user layer additionally able to
//! mask a chord bound by any earlier layer (Task 2.4 — see
//! `super::resolve`'s module docs for how `layered` honors a mask).
//!
//! `preset` ([`super::presets`]'s shipped preset files, Task 2.3) and
//! `variant` (the terminal variant, Phase 3½) are each optional: a caller
//! with no preset selected, or a frontend with no terminal-specific
//! alternates, omits that layer entirely. `user` (Task 2.1's persisted
//! overrides store) is always applied last, per the keymap-customization
//! spec's "user overrides resolve above every shipped layer".
//!
//! # Callers inject the stores; this module does not resolve them
//! [`default_keymap_with_user_overrides`] and
//! [`default_keymap_with_terminal_and_user_overrides`] take a
//! [`KeymapSources`] naming the stores the caller has **already resolved**,
//! rather than reaching for the platform default path themselves. That is
//! not a style preference: every frontend resolves its own settings file
//! (`helm-desktop` honors `HELM_SETTINGS_FILE`, `helm-cli` honors
//! `--settings-store`), so composing from `SettingsStore::open_default()`
//! meant `helm-cli settings set keymap.preset … --settings-store /tmp/x`
//! wrote the selection to one file and the next command read it from a
//! different one — and every desktop e2e run, which always overrides the
//! path, composed its keymap from the real developer or CI machine's
//! `settings.toml` instead of its fixture.
//!
//! A caller with genuinely nothing to inject may leave a field `None`, and
//! the platform default store is used for that layer. `helm-tui` does this
//! today: it has no settings-file policy module of its own.
//!
//! # A bad config file must not brick the app
//! Composition reads two user-editable files, and either can be broken by
//! hand — a typo in one of `settings.toml`'s enumerated fields, an
//! unparseable chord in `keymap.toml`. Neither is fatal here. A layer that
//! cannot be loaded is **skipped**, the shipped default bindings stay in
//! force, and the reason is returned on [`ComposedKeymap::errors`] for the
//! shell to surface. The alternative — propagating the error — took down
//! `helm-desktop` before its window was ever constructed, `helm-tui`, and
//! *every* `helm-cli` subcommand, because they all build a keymap at
//! startup. It also reversed a policy `helm-desktop`'s own `state.rs`
//! documents: the settings store is resolved but deliberately not read at
//! open, so a bad `settings.toml` surfaces as a typed error on
//! `Query::Settings` rather than as a dead app.
//!
//! This is what keeps recovery reachable, too. The keymap-customization
//! spec requires that "recovery does not require editing the file by hand",
//! and every `helm-cli` subcommand — including a future `keymap reset` —
//! reaches the workspace through one constructor that composes a keymap
//! first. Because that constructor no longer fails on a broken file, reset
//! can run through the same path as everything else instead of having to
//! bypass it.
//!
//! Failing to load a *shipped* layer (`default.toml`, a preset overlay, the
//! terminal variant) is still an error: those are compiled into the binary
//! and snapshot-tested, so a failure there is a build defect, not something
//! a user can cause or fix.

use std::fmt;
use std::path::PathBuf;

use super::default::default_keymap;
use super::presets::preset_keymap;
use super::resolve::Keymap;
use super::terminal::terminal_keymap;
use super::user::{UserKeymapStore, UserOverrides};
use crate::command::phase2a_commands;
use crate::error::Result;
use crate::settings::SettingsStore;

/// The already-resolved stores a composition reads its configured layers
/// from. See the module docs: callers inject what they resolved.
///
/// `None` means "I have no store of my own for this layer" and falls back
/// to the platform default path — a deliberate, visible choice at the call
/// site, not a hidden default inside the composition.
#[derive(Debug, Clone, Copy, Default)]
pub struct KeymapSources<'a> {
    /// Where `[keymap] preset` is read from.
    pub settings: Option<&'a SettingsStore>,
    /// Where the user's `keymap.toml` overrides are read from.
    pub user: Option<&'a UserKeymapStore>,
}

/// One user-editable configuration file the composition could not read, and
/// which layer was dropped as a result.
///
/// Carried out of the composition rather than returned as an `Err` so the
/// app still opens with working keys — see the module docs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeymapConfigError {
    /// The file to fix.
    pub path: PathBuf,
    /// What the loader said about it.
    pub reason: String,
    /// The layer that was skipped, in words a user can act on.
    pub layer: &'static str,
}

impl fmt::Display for KeymapConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {} — {} ignored; the shipped default key bindings are in use until that file is fixed",
            self.path.display(),
            self.reason,
            self.layer
        )
    }
}

/// A composed keymap, plus every configured layer that had to be skipped to
/// produce it. `errors` is empty in the normal case.
#[derive(Debug, Clone)]
pub struct ComposedKeymap {
    /// The map to bind keys with. Never partial: a skipped layer means the
    /// layers below it still apply.
    pub keymap: Keymap,
    /// Actionable reasons a configured layer was skipped.
    pub errors: Vec<KeymapConfigError>,
}

/// Compose the full keymap layer stack. See the module docs for the layer
/// order and which layers are optional.
pub fn compose(
    default: &Keymap,
    preset: Option<&Keymap>,
    variant: Option<&Keymap>,
    user: &Keymap,
) -> Keymap {
    let mut effective = default.clone();
    if let Some(preset) = preset {
        effective = Keymap::layered(&effective, preset);
    }
    if let Some(variant) = variant {
        effective = Keymap::layered(&effective, variant);
    }
    Keymap::layered(&effective, user)
}

/// The preset overlay [`compose`]'s `preset` parameter takes for whatever
/// `[keymap] preset` `sources` currently has persisted (Task 2.3), or the
/// actionable reason the settings file could not be read.
///
/// A missing settings file is not a failure — [`SettingsStore::load`]
/// yields [`crate::settings::Settings::default`], whose preset is
/// `helm-default`, which itself contributes no overlay (see
/// [`preset_keymap`]'s docs).
///
/// There is deliberately no second, store-taking helper beside this one.
/// The previous shape had exactly that, every test drove it, and the entry
/// points quietly went on reading the platform default path instead. This
/// is the function production calls, so it is the function tests call.
///
/// A *shipped* preset overlay that fails to load is a build defect and is
/// propagated as a hard error; only reading the user's `settings.toml` is
/// soft-failed here.
fn preset_layer(
    sources: &KeymapSources<'_>,
) -> Result<std::result::Result<Option<Keymap>, KeymapConfigError>> {
    let owned;
    let store = match sources.settings {
        Some(store) => store,
        None => match SettingsStore::open_default() {
            Ok(store) => {
                owned = store;
                &owned
            }
            Err(err) => {
                return Ok(Err(KeymapConfigError {
                    path: PathBuf::from("<platform data dir>/settings.toml"),
                    reason: err.to_string(),
                    layer: "the selected keymap preset",
                }))
            }
        },
    };

    let settings = match store.load() {
        Ok(settings) => settings,
        Err(err) => {
            return Ok(Err(KeymapConfigError {
                path: store.path().to_path_buf(),
                reason: err.to_string(),
                layer: "the selected keymap preset",
            }))
        }
    };
    Ok(Ok(preset_keymap(settings.keymap.preset)?))
}

/// The user's override layer for `sources`, or the actionable reason
/// `keymap.toml` could not be read. A missing file is not a failure — it is
/// an empty override document.
fn user_layer(
    sources: &KeymapSources<'_>,
) -> std::result::Result<UserOverrides, KeymapConfigError> {
    let owned;
    let store = match sources.user {
        Some(store) => store,
        None => match UserKeymapStore::open_default() {
            Ok(store) => {
                owned = store;
                &owned
            }
            Err(err) => {
                return Err(KeymapConfigError {
                    path: PathBuf::from("<platform data dir>/keymap.toml"),
                    reason: err.to_string(),
                    layer: "your keymap.toml overrides",
                })
            }
        },
    };

    store
        .load(&phase2a_commands())
        .map_err(|err| KeymapConfigError {
            path: store.path().to_path_buf(),
            reason: err.to_string(),
            layer: "your keymap.toml overrides",
        })
}

/// The shipped default map layered with the persisted preset selection
/// (Task 2.3) and the user's persisted overrides — no terminal variant.
///
/// Runtime integrity: the live callers are `helm-desktop`'s
/// `ShellState::open` (passing the store it resolved from
/// `HELM_SETTINGS_FILE` / `HELM_KEYMAP_FILE`) and `helm-cli`'s
/// `DispatchContext::with_stores` (passing the store it resolved from
/// `--settings-store` / `--keymap-store`).
///
/// # Errors
/// Only a shipped layer failing to load — see the module docs. A broken
/// `settings.toml` or `keymap.toml` comes back on
/// [`ComposedKeymap::errors`], not here.
pub fn default_keymap_with_user_overrides(sources: KeymapSources<'_>) -> Result<ComposedKeymap> {
    compose_from_sources(sources, None)
}

/// The one place both entry points compose from, so the terminal variant
/// cannot drift out of the documented layer order or lose a config error.
fn compose_from_sources(
    sources: KeymapSources<'_>,
    variant: Option<&Keymap>,
) -> Result<ComposedKeymap> {
    let default = default_keymap()?;
    let mut errors = Vec::new();

    let preset = match preset_layer(&sources)? {
        Ok(preset) => preset,
        Err(config_error) => {
            errors.push(config_error);
            None
        }
    };
    let user = match user_layer(&sources) {
        Ok(user) => user,
        Err(config_error) => {
            errors.push(config_error);
            UserOverrides::default()
        }
    };

    Ok(ComposedKeymap {
        keymap: compose(&default, preset.as_ref(), variant, user.layer()),
        errors,
    })
}

/// The shipped default map layered with the persisted preset selection
/// (Task 2.3), the terminal variant, then the user's persisted overrides.
///
/// Runtime integrity: the live caller is `helm-tui`'s `ShellState::open`.
///
/// # Errors
/// Same contract as [`default_keymap_with_user_overrides`].
pub fn default_keymap_with_terminal_and_user_overrides(
    sources: KeymapSources<'_>,
) -> Result<ComposedKeymap> {
    let variant = terminal_keymap()?;
    compose_from_sources(sources, Some(&variant))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::Resolution;
    use std::collections::HashMap;

    fn keymap_from(pairs: Vec<(&str, &str)>) -> Keymap {
        let mut bindings = HashMap::new();
        for (chord_text, command) in pairs {
            let seq = super::super::chord::parse_chord_sequence(chord_text)
                .expect("test chord text must parse");
            bindings.insert(
                seq,
                super::super::resolve::Binding {
                    command: command.to_string(),
                    args: serde_json::Value::Null,
                },
            );
        }
        Keymap::from_bindings(bindings, Default::default())
    }

    fn resolve_one(keymap: &Keymap, chord_text: &str) -> Resolution {
        let chord = chord_text.parse().expect("test chord text must parse");
        keymap.resolver().feed(chord)
    }

    fn command_id(resolution: &Resolution) -> &str {
        match resolution {
            Resolution::Command { id, .. } => id,
            other => panic!("expected Resolution::Command, got {other:?}"),
        }
    }

    /// Every losing layer below binds `Ctrl+Z` to a DIFFERENT command from
    /// the winner (per the brief: a fixture where every layer agrees would
    /// only prove layering ran, not that it picked correctly).
    fn four_layer_fixture() -> (Keymap, Keymap, Keymap, Keymap) {
        (
            keymap_from(vec![("Ctrl+Z", "default.cmd")]),
            keymap_from(vec![("Ctrl+Z", "preset.cmd")]),
            keymap_from(vec![("Ctrl+Z", "variant.cmd")]),
            keymap_from(vec![("Ctrl+Z", "user.cmd")]),
        )
    }

    #[test]
    fn user_override_beats_shipped_default() {
        let (default, _preset, _variant, user) = four_layer_fixture();
        let composed = compose(&default, None, None, &user);
        assert_eq!(command_id(&resolve_one(&composed, "Ctrl+Z")), "user.cmd");
    }

    #[test]
    fn user_override_beats_preset() {
        let (default, preset, _variant, user) = four_layer_fixture();
        let composed = compose(&default, Some(&preset), None, &user);
        assert_eq!(command_id(&resolve_one(&composed, "Ctrl+Z")), "user.cmd");
    }

    #[test]
    fn user_override_beats_terminal_variant() {
        let (default, _preset, variant, user) = four_layer_fixture();
        let composed = compose(&default, None, Some(&variant), &user);
        assert_eq!(command_id(&resolve_one(&composed, "Ctrl+Z")), "user.cmd");
    }

    #[test]
    fn user_override_beats_every_layer_at_once() {
        let (default, preset, variant, user) = four_layer_fixture();
        let composed = compose(&default, Some(&preset), Some(&variant), &user);
        assert_eq!(command_id(&resolve_one(&composed, "Ctrl+Z")), "user.cmd");
    }

    #[test]
    fn preset_beats_default_when_variant_and_user_are_silent() {
        let (default, preset, _variant, _user) = four_layer_fixture();
        let silent_user = Keymap::default();
        let composed = compose(&default, Some(&preset), None, &silent_user);
        assert_eq!(command_id(&resolve_one(&composed, "Ctrl+Z")), "preset.cmd");
    }

    #[test]
    fn terminal_variant_beats_preset_when_user_is_silent() {
        let (default, preset, variant, _user) = four_layer_fixture();
        let silent_user = Keymap::default();
        let composed = compose(&default, Some(&preset), Some(&variant), &silent_user);
        assert_eq!(command_id(&resolve_one(&composed, "Ctrl+Z")), "variant.cmd");
    }

    /// A chord none of preset/variant/user mention must still resolve
    /// through the base default layer — proves the extra layers don't
    /// clobber unrelated bindings, only override matching chords.
    #[test]
    fn untouched_chord_resolves_through_the_base_default_layer() {
        let mut default = keymap_from(vec![("Ctrl+Z", "default.cmd")]);
        let untouched = keymap_from(vec![("Ctrl+Y", "default.only")]);
        default = Keymap::layered(&default, &untouched);
        let (_ignored_default, preset, variant, user) = four_layer_fixture();

        let composed = compose(&default, Some(&preset), Some(&variant), &user);
        assert_eq!(
            command_id(&resolve_one(&composed, "Ctrl+Y")),
            "default.only",
            "a chord no override layer touches must still resolve through the base default"
        );
    }

    /// Genuine end-to-end proof (Runtime integrity: "no stub-with-success",
    /// "layering must genuinely change resolution"): write a REAL
    /// `keymap.toml` to a temp path, load it through the REAL store against
    /// the REAL command catalog, and compose it with the REAL shipped
    /// default. The overridden chord and replacement command are both
    /// derived from the loaded data, never hardcoded, per the brief's
    /// "derive expected values from the loaded map in code" rule.
    #[test]
    fn a_saved_user_override_genuinely_changes_what_the_shipped_default_resolves_to() {
        let commands = phase2a_commands();
        let default = default_keymap().expect("shipped default must load");

        let (chord_seq, original_command) = default
            .bindings()
            .find(|(seq, _)| seq.len() == 1)
            .map(|(seq, b)| (seq.to_vec(), b.command.clone()))
            .expect("shipped default has at least one single-chord binding");
        let chord_text = super::super::chord::display_sequence(&chord_seq);

        let replacement_command = commands
            .iter()
            .map(|m| m.id.as_str())
            .find(|id| *id != original_command)
            .expect("catalog has more than one registered command");

        let dir = tempfile::tempdir().expect("tempdir");
        let store = UserKeymapStore::at(dir.path().join("keymap.toml"));
        std::fs::write(
            store.path(),
            format!("[[binding]]\nchord = \"{chord_text}\"\ncommand = \"{replacement_command}\"\n"),
        )
        .expect("write real user override file");

        let user = store
            .load(&commands)
            .expect("real user override file must load");
        let composed = compose(&default, None, None, user.layer());

        let mut resolver = composed.resolver();
        let mut resolution = Resolution::Unbound;
        for chord in &chord_seq {
            resolution = resolver.feed(*chord);
        }

        assert_ne!(replacement_command, original_command);
        assert_eq!(
            resolution,
            Resolution::Command {
                id: replacement_command.to_string(),
                args: serde_json::Value::Null,
            },
            "the on-disk user override must win over the shipped default after composition"
        );
    }

    /// An empty pair of stores in a temp dir, standing in for a fresh
    /// install. Injected rather than left to the platform default so this
    /// suite never reads — and never depends on — the developer's or CI
    /// machine's real `settings.toml`/`keymap.toml`.
    fn empty_stores() -> (tempfile::TempDir, SettingsStore, UserKeymapStore) {
        let dir = tempfile::tempdir().expect("tempdir");
        let settings = SettingsStore::at(dir.path().join("settings.toml"));
        let user = UserKeymapStore::at(dir.path().join("keymap.toml"));
        (dir, settings, user)
    }

    fn sources<'a>(settings: &'a SettingsStore, user: &'a UserKeymapStore) -> KeymapSources<'a> {
        KeymapSources {
            settings: Some(settings),
            user: Some(user),
        }
    }

    #[test]
    fn default_keymap_with_user_overrides_matches_shipped_default_when_no_override_file_exists() {
        let (_dir, settings, user) = empty_stores();
        let with_overlay = default_keymap_with_user_overrides(sources(&settings, &user))
            .expect("must load even when no override file is present");
        let base = default_keymap().expect("shipped default must load");
        assert_eq!(
            with_overlay.keymap.bindings().count(),
            base.bindings().count()
        );
        assert!(
            with_overlay.errors.is_empty(),
            "a fresh install has nothing to report"
        );
    }

    #[test]
    fn default_keymap_with_terminal_and_user_overrides_loads() {
        let (_dir, settings, user) = empty_stores();
        default_keymap_with_terminal_and_user_overrides(sources(&settings, &user))
            .expect("must load even when no override file is present");
    }

    /// REJECT-1, the blind spot itself: the entry point the three frontends
    /// actually call must read the preset from the store its CALLER
    /// resolved, not from the platform default path. Every earlier preset
    /// test drove the injectable seam beside the entry points, so the entry
    /// points could — and did — ignore it entirely.
    ///
    /// Everything asserted is derived here in code: the "with preset"
    /// meaning comes from loading the shipped preset overlay itself, and the
    /// "without preset" meaning from the shipped default map. Neither is
    /// quoted from a brief.
    #[test]
    fn the_production_entry_point_reads_the_preset_from_the_injected_settings_store() {
        let (_dir, settings, user) = empty_stores();
        settings
            .save(&crate::settings::Settings {
                keymap: crate::settings::KeymapSettings {
                    preset: crate::settings::KeymapPreset::VanillaTc,
                },
                ..crate::settings::Settings::default()
            })
            .expect("persist a vanilla-tc selection into the INJECTED store");

        // Derived, not quoted: what the preset overlay itself binds Ctrl+F
        // to, and what the shipped default binds it to. The test is only
        // meaningful if those differ, so assert that first.
        let overlay =
            super::super::presets::preset_keymap(crate::settings::KeymapPreset::VanillaTc)
                .expect("shipped preset must load")
                .expect("vanilla-tc contributes an overlay");
        let preset_meaning = command_id(&resolve_one(&overlay, "Ctrl+F")).to_string();
        let default_meaning = {
            let base = default_keymap().expect("shipped default must load");
            command_id(&resolve_one(&base, "Ctrl+F")).to_string()
        };
        assert_ne!(
            preset_meaning, default_meaning,
            "fixture sanity: the preset must deviate from the default for this chord, or the \
             assertion below could not tell the two stores apart"
        );

        let composed = default_keymap_with_user_overrides(sources(&settings, &user))
            .expect("composition must succeed");
        assert_eq!(
            command_id(&resolve_one(&composed.keymap, "Ctrl+F")),
            preset_meaning,
            "the composed map must reflect the preset persisted in the INJECTED settings store; \
             reading the platform default path instead is REJECT-1"
        );
    }

    /// The same blind spot on the terminal-variant entry point (`helm-tui`).
    #[test]
    fn the_terminal_entry_point_reads_the_preset_from_the_injected_settings_store() {
        let (_dir, settings, user) = empty_stores();
        settings
            .save(&crate::settings::Settings {
                keymap: crate::settings::KeymapSettings {
                    preset: crate::settings::KeymapPreset::VanillaTc,
                },
                ..crate::settings::Settings::default()
            })
            .expect("persist a vanilla-tc selection into the INJECTED store");

        let overlay =
            super::super::presets::preset_keymap(crate::settings::KeymapPreset::VanillaTc)
                .expect("shipped preset must load")
                .expect("vanilla-tc contributes an overlay");
        let preset_meaning = command_id(&resolve_one(&overlay, "Ctrl+F")).to_string();

        let composed = default_keymap_with_terminal_and_user_overrides(sources(&settings, &user))
            .expect("composition must succeed");
        assert_eq!(
            command_id(&resolve_one(&composed.keymap, "Ctrl+F")),
            preset_meaning
        );
    }

    /// REJECT-1's other half: the user override layer must come from the
    /// INJECTED `keymap.toml`, not the platform data dir. Both the chord and
    /// the replacement command are derived from the shipped map and the real
    /// catalog.
    #[test]
    fn the_production_entry_point_reads_overrides_from_the_injected_keymap_store() {
        let (_dir, settings, user) = empty_stores();
        let base = default_keymap().expect("shipped default must load");
        let (chord_seq, original_command) = base
            .bindings()
            .find(|(seq, _)| seq.len() == 1)
            .map(|(seq, b)| (seq.to_vec(), b.command.clone()))
            .expect("shipped default has at least one single-chord binding");
        let chord_text = super::super::chord::display_sequence(&chord_seq);
        let replacement = phase2a_commands()
            .iter()
            .map(|m| m.id.as_str().to_string())
            .find(|id| *id != original_command)
            .expect("catalog has more than one command");

        std::fs::write(
            user.path(),
            format!("[[binding]]\nchord = \"{chord_text}\"\ncommand = \"{replacement}\"\n"),
        )
        .expect("write a real override file at the INJECTED path");

        let composed = default_keymap_with_user_overrides(sources(&settings, &user))
            .expect("composition must succeed");
        let mut resolver = composed.keymap.resolver();
        let mut resolution = Resolution::Unbound;
        for chord in &chord_seq {
            resolution = resolver.feed(*chord);
        }
        assert_ne!(replacement, original_command, "fixture sanity");
        assert_eq!(
            resolution,
            Resolution::Command {
                id: replacement,
                args: serde_json::Value::Null,
            },
            "the override in the INJECTED keymap.toml must win over the shipped default"
        );
    }

    /// REJECT-2: a `settings.toml` a user broke by hand — here, exactly the
    /// review's example of a typo in one of group 1's enumerated fields —
    /// must NOT take the app down. Composition succeeds, the shipped default
    /// bindings are in force, and the reason names the file.
    #[test]
    fn a_settings_file_with_a_bad_enumerated_value_falls_back_to_default_keys_and_says_why() {
        let (_dir, settings, user) = empty_stores();
        std::fs::write(
            settings.path(),
            "version = 1\n\n[panel]\nsort_key = \"owner\"\n",
        )
        .expect("write a settings.toml a user could plausibly hand-edit into");
        // Fixture sanity: this really is a load failure, not an ignored key.
        settings
            .load()
            .expect_err("fixture must actually fail to load, or this test proves nothing");

        let composed = default_keymap_with_user_overrides(sources(&settings, &user))
            .expect("a broken settings.toml must not abort startup");

        let base = default_keymap().expect("shipped default must load");
        assert_eq!(
            composed.keymap.bindings().count(),
            base.bindings().count(),
            "the shipped default bindings must be in force"
        );
        let reported = composed
            .errors
            .iter()
            .find(|e| e.path == settings.path())
            .unwrap_or_else(|| panic!("the failure must be reported, got {:?}", composed.errors));
        assert!(
            !reported.reason.is_empty(),
            "a recorded failure with no reason is a swallowed error"
        );
        assert!(
            reported
                .to_string()
                .contains(&settings.path().display().to_string()),
            "the surfaced message must name the file to fix, got: {reported}"
        );
    }

    /// REJECT-2 for the other file: a malformed `keymap.toml` must fail
    /// loudly — an actionable, surfaced reason — but not unusably. The app
    /// opens on the shipped default bindings.
    #[test]
    fn a_malformed_keymap_file_falls_back_to_default_keys_and_says_why() {
        let (_dir, settings, user) = empty_stores();
        std::fs::write(
            user.path(),
            "[[binding]]\nchord = \"Ctrl+Bogus\"\ncommand = \"nav.parent\"\n",
        )
        .expect("write a malformed override file");

        let composed = default_keymap_with_user_overrides(sources(&settings, &user))
            .expect("a malformed keymap.toml must not abort startup");

        let base = default_keymap().expect("shipped default must load");
        assert_eq!(composed.keymap.bindings().count(), base.bindings().count());
        let reported = composed
            .errors
            .iter()
            .find(|e| e.path == user.path())
            .unwrap_or_else(|| panic!("the failure must be reported, got {:?}", composed.errors));
        assert!(
            reported.reason.contains("Ctrl+Bogus"),
            "the reason must name the offending chord, got: {}",
            reported.reason
        );
    }

    /// Both files broken at once: neither failure hides the other, and the
    /// app still opens.
    #[test]
    fn both_config_files_broken_reports_both_and_still_composes() {
        let (_dir, settings, user) = empty_stores();
        std::fs::write(settings.path(), "this is not [ valid toml").expect("write");
        std::fs::write(user.path(), "this is not [ valid toml").expect("write");

        let composed = default_keymap_with_user_overrides(sources(&settings, &user))
            .expect("two broken files must still not abort startup");
        assert_eq!(
            composed.errors.len(),
            2,
            "both files must be reported, got {:?}",
            composed.errors
        );
        let base = default_keymap().expect("shipped default must load");
        assert_eq!(composed.keymap.bindings().count(), base.bindings().count());
    }

    /// keymap-customization spec, "the selection persists" scenario's other
    /// half (the round trip itself is already covered by
    /// `settings::tests::keymap_section_round_trips`; this proves the
    /// *keymap layer* actually reads what was persisted): a missing
    /// settings file — same as a fresh install, or a reload before anyone
    /// has selected a preset — must contribute no overlay, matching
    /// `KeymapPreset::default()` (`helm-default`).
    /// Drive the real `preset_layer`, unwrapping both of its layers: the
    /// outer `Result` is the shipped-asset contract, the inner one the
    /// user's settings file.
    fn preset_layer_for(store: &SettingsStore) -> Option<Keymap> {
        preset_layer(&KeymapSources {
            settings: Some(store),
            user: None,
        })
        .expect("the shipped preset overlay must load")
        .expect("a missing or valid settings file must not fail")
    }

    #[test]
    fn preset_layer_is_none_when_no_settings_file_exists() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = crate::settings::SettingsStore::at(dir.path().join("settings.toml"));

        let overlay = preset_layer_for(&store);
        assert!(
            overlay.is_none(),
            "no persisted selection must mean no overlay, matching KeymapPreset::default()"
        );
    }

    /// Genuine end-to-end proof, mirroring
    /// `a_saved_user_override_genuinely_changes_what_the_shipped_default_resolves_to`
    /// above: write a REAL `settings.toml` selecting `vanilla-tc` via the
    /// REAL [`crate::settings::SettingsStore`], reload it (a fresh `load()`
    /// call, standing in for "a new process"), and prove the resulting
    /// overlay is what a persisted selection is supposed to produce —
    /// discriminating against Helm's own Ctrl+F meaning, read from the
    /// shipped default map rather than hardcoded.
    #[test]
    fn preset_layer_reads_a_persisted_vanilla_tc_selection() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = crate::settings::SettingsStore::at(dir.path().join("settings.toml"));
        store
            .save(&crate::settings::Settings {
                keymap: crate::settings::KeymapSettings {
                    preset: crate::settings::KeymapPreset::VanillaTc,
                },
                ..crate::settings::Settings::default()
            })
            .expect("save a real settings.toml selecting vanilla-tc");

        // Reload through a fresh `SettingsStore` value, standing in for the
        // "new process" the spec scenario names.
        let reloaded = crate::settings::SettingsStore::at(store.path().to_path_buf());
        let overlay = preset_layer_for(&reloaded).expect("vanilla-tc must contribute an overlay");

        let helm_meaning = {
            let default = default_keymap().expect("shipped default must load");
            command_id(&resolve_one(&default, "Ctrl+F")).to_string()
        };
        let tc_meaning = command_id(&resolve_one(&overlay, "Ctrl+F")).to_string();
        assert_ne!(
            tc_meaning, helm_meaning,
            "the persisted vanilla-tc selection must change Ctrl+F's resolution"
        );
        assert_eq!(tc_meaning, "connections.connect");
    }

    /// Runtime integrity: a persisted preset selection must genuinely
    /// change what the FULL composed layer stack — default -> preset ->
    /// user, the same shape `default_keymap_with_user_overrides` builds —
    /// resolves a deviated chord to, not merely round-trip through the
    /// settings store in isolation.
    #[test]
    fn a_persisted_preset_selection_genuinely_changes_the_composed_map() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = crate::settings::SettingsStore::at(dir.path().join("settings.toml"));
        store
            .save(&crate::settings::Settings {
                keymap: crate::settings::KeymapSettings {
                    preset: crate::settings::KeymapPreset::VanillaTc,
                },
                ..crate::settings::Settings::default()
            })
            .expect("save a real settings.toml selecting vanilla-tc");

        let default = default_keymap().expect("shipped default must load");
        let no_preset_composed = compose(&default, None, None, &Keymap::default());
        let no_preset_meaning = command_id(&resolve_one(&no_preset_composed, "Ctrl+F")).to_string();

        let overlay = preset_layer_for(&store).expect("vanilla-tc must contribute an overlay");
        let with_preset_composed = compose(&default, Some(&overlay), None, &Keymap::default());
        let with_preset_meaning =
            command_id(&resolve_one(&with_preset_composed, "Ctrl+F")).to_string();

        assert_ne!(
            with_preset_meaning, no_preset_meaning,
            "selecting vanilla-tc must change what the composed map resolves Ctrl+F to"
        );
        assert_eq!(with_preset_meaning, "connections.connect");
    }
}
