//! Keymap presets (Task 2.3): data files layered as [`super::compose`]'s
//! optional `preset` argument, selected by `[keymap] preset` in the
//! settings store ([`crate::settings::KeymapPreset`]). Same load path as
//! `default.rs`/`terminal.rs`: TOML -> [`super::loader::load`] -> validated
//! against the real Phase 2A command catalog.
//!
//! `helm-default` is the shipped map exactly as it ships (§7.2), so it
//! contributes **no overlay** — there is deliberately no
//! `helm-default.toml`. Shipping one would be a flattened copy of
//! `default.toml` that silently freezes today's defaults for anyone who
//! selects the preset, which the keymap-customization spec forbids.
//!
//! `vanilla-tc` restores Helm's two documented Total Commander deviations
//! (`docs/ARCHITECTURE.md` §7.2). It is **deliberately incomplete today**:
//! it can only restore `Ctrl+F` (-> `connections.connect`, TC's "connect to
//! a remote" meaning). `Ctrl+P` must point at `file.copy_path`, which task
//! 4.1 hasn't registered yet — [`super::loader::load`] validates every
//! binding's command id against the catalog, so binding it now would fail
//! `vanilla-tc.toml` to load outright rather than silently omit it. Task
//! 4.4 adds that binding once `file.copy_path` exists; see
//! `vanilla-tc.toml`'s own header for the same note.

use super::loader::load;
use super::resolve::Keymap;
use crate::command::phase2a_commands;
use crate::error::Result;
use crate::settings::KeymapPreset;

/// TOML source for the `vanilla-tc` preset overlay.
const VANILLA_TC_KEYMAP_TOML: &str = include_str!("vanilla-tc.toml");

/// Load the `vanilla-tc` preset overlay alone (no base map). Useful for
/// tests and for callers that layer manually.
///
/// # Errors
/// Same contract as [`super::load_keymap`]: malformed TOML, unparseable
/// chord, or a binding to an unregistered command id.
pub fn vanilla_tc_keymap() -> Result<Keymap> {
    load(VANILLA_TC_KEYMAP_TOML, &phase2a_commands())
}

/// Resolve the overlay [`compose`](super::compose::compose)'s `preset`
/// parameter takes for a selected [`KeymapPreset`]. `helm-default`
/// contributes no overlay at all (`None`) — see this module's docs for why
/// there is no `helm-default.toml`.
///
/// # Errors
/// Same contract as [`vanilla_tc_keymap`] when `preset` is `VanillaTc`.
pub fn preset_keymap(preset: KeymapPreset) -> Result<Option<Keymap>> {
    match preset {
        KeymapPreset::HelmDefault => Ok(None),
        KeymapPreset::VanillaTc => Ok(Some(vanilla_tc_keymap()?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::default::default_keymap;
    use crate::keymap::Resolution;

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

    /// keymap-customization spec, "the default preset changes nothing"
    /// scenario: `helm-default` contributes no overlay at all, not an
    /// overlay that happens to restate the base map.
    #[test]
    fn helm_default_preset_contributes_no_overlay() {
        assert!(
            preset_keymap(KeymapPreset::HelmDefault)
                .expect("helm-default must resolve without error")
                .is_none(),
            "helm-default must contribute no overlay, per the spec's flattened-copy ban"
        );
    }

    #[test]
    fn vanilla_tc_preset_loads() {
        vanilla_tc_keymap().expect("shipped vanilla-tc.toml must load without error");
    }

    /// keymap-customization spec, "the vanilla preset restores the deviated
    /// chords" scenario (today, only Ctrl+F is expressible — Ctrl+P follows
    /// task 4.4). Discriminating fixture: assert the TC meaning wins AND
    /// that Helm's own meaning — read from the shipped default map, never
    /// hardcoded — no longer wins, so a layering bug that left both bound
    /// would still fail this.
    #[test]
    fn vanilla_tc_restores_ctrl_f_to_its_tc_meaning() {
        let helm_meaning = {
            let default = default_keymap().expect("shipped default must load");
            command_id(&resolve_one(&default, "Ctrl+F")).to_string()
        };

        let overlay = preset_keymap(KeymapPreset::VanillaTc)
            .expect("vanilla-tc must resolve without error")
            .expect("vanilla-tc must contribute an overlay");

        let tc_meaning = command_id(&resolve_one(&overlay, "Ctrl+F")).to_string();
        assert_ne!(
            tc_meaning, helm_meaning,
            "vanilla-tc's Ctrl+F must differ from Helm's own documented Ctrl+F meaning"
        );
        assert_eq!(
            tc_meaning, "connections.connect",
            "vanilla-tc's Ctrl+F must resolve to TC's 'connect to a remote' meaning"
        );
    }
}
