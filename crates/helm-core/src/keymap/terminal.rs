//! Terminal keymap variant (Phase 3½): terminal-safe alternates layered
//! over the shipped Total Commander default map.
//!
//! See `terminal.toml`'s header and `docs/ARCHITECTURE.md` §7.2's terminal
//! variant paragraph for rationale. `helm-tui` loads the layered map via
//! [`default_keymap_with_terminal`]; nothing else calls this yet.

use super::default::default_keymap;
use super::loader::load;
use super::resolve::Keymap;
use crate::command::phase2a_commands;
use crate::error::Result;

/// TOML source for the terminal keymap variant — alternates only, not a
/// full replacement map. Layer over [`default_keymap`] with
/// [`default_keymap_with_terminal`].
const TERMINAL_KEYMAP_TOML: &str = include_str!("terminal.toml");

/// Load the terminal variant bindings alone (no base map). Useful for
/// tests and for callers that layer manually.
///
/// # Errors
/// Same contract as [`super::load_keymap`]: malformed TOML, unparseable
/// chord, or binding to an unregistered command id.
pub fn terminal_keymap() -> Result<Keymap> {
    load(TERMINAL_KEYMAP_TOML, &phase2a_commands())
}

/// Build the shipped default [`Keymap`] layered with the terminal variant:
/// every base binding is kept unless the variant overrides the same chord
/// sequence; variant bindings add alternates for terminal-hostile chords.
///
/// # Errors
/// If either `default.toml` or `terminal.toml` regresses.
pub fn default_keymap_with_terminal() -> Result<Keymap> {
    let base = default_keymap()?;
    let variant = terminal_keymap()?;
    Ok(Keymap::layered(&base, &variant))
}

#[cfg(test)]
mod tests {
    use super::*;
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

    mod terminal_variant {
        use super::*;

        #[test]
        fn terminal_variant_loads() {
            terminal_keymap().expect("shipped terminal.toml must load without error");
            default_keymap_with_terminal().expect("layered map must load without error");
        }

        /// keymap spec: layered map keeps F8 on trash.
        #[test]
        fn terminal_variant_keeps_f8_on_trash() {
            let keymap = default_keymap_with_terminal().expect("load");
            assert_eq!(
                command_id(&resolve_one(&keymap, "F8")),
                "file.trash",
                "F8 must stay bound to recoverable delete on the layered map"
            );
        }

        /// keymap spec: variant adds an alternate without removing the base chord.
        #[test]
        fn terminal_variant_adds_alternate_without_removing_base_chord() {
            let keymap = default_keymap_with_terminal().expect("load");
            assert_eq!(
                command_id(&resolve_one(&keymap, "Num +")),
                "select.pattern",
                "base Num + chord must still resolve"
            );
            assert_eq!(
                command_id(&resolve_one(&keymap, "+")),
                "select.pattern",
                "terminal alternate + must resolve to the same command"
            );
        }

        /// F5–F8, Tab, Enter, and Backspace stay on their default commands.
        #[test]
        fn terminal_variant_preserves_core_tc_chords() {
            let keymap = default_keymap_with_terminal().expect("load");

            for (chord, id) in [
                ("Tab", "panel.switch"),
                ("Enter", "nav.enter"),
                ("Backspace", "nav.parent"),
                ("F5", "file.copy"),
                ("F6", "file.move"),
                ("F7", "file.mkdir"),
                ("F8", "file.trash"),
            ] {
                assert_eq!(
                    command_id(&resolve_one(&keymap, chord)),
                    id,
                    "{chord} must keep its default binding on the layered map"
                );
            }
        }
    }
}
