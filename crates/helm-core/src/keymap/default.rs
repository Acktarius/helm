//! The shipped Total Commander default keymap (Task 4.5) and its
//! default-binding snapshot guard (Task 4.6).

use super::loader::load;
use super::resolve::Keymap;
use crate::command::phase2a_commands;
use crate::error::Result;

/// TOML source for Helm's default keymap — see `default.toml`'s own header
/// comment for the full rationale and the §7.2 deviations.
const DEFAULT_KEYMAP_TOML: &str = include_str!("default.toml");

/// Build the shipped default [`Keymap`]: Total Commander bindings for
/// every command Phase 2A registers, loaded and validated the same way
/// any custom keymap would be ([`super::load_keymap`]), against the real
/// Phase-2A catalog ([`crate::phase2a_commands`]).
///
/// # Errors
/// Only if `default.toml` itself regresses — an unparseable chord, or a
/// binding to a since-renamed/removed command id. That would be a bug in
/// this crate, not something a caller can trigger.
pub fn default_keymap() -> Result<Keymap> {
    load(DEFAULT_KEYMAP_TOML, &phase2a_commands())
}

#[cfg(test)]
mod tests {
    use super::super::chord::display_sequence;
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

    #[test]
    fn default_keymap_loads() {
        default_keymap().expect("shipped default.toml must load without error");
    }

    /// keymap spec, "TC navigation bindings resolve" scenario.
    #[test]
    fn tc_navigation_bindings_resolve() {
        let keymap = default_keymap().expect("load");
        assert_eq!(command_id(&resolve_one(&keymap, "Tab")), "panel.switch");
        assert_eq!(command_id(&resolve_one(&keymap, "Enter")), "nav.enter");
        assert_eq!(command_id(&resolve_one(&keymap, "Backspace")), "nav.parent");
        assert_eq!(command_id(&resolve_one(&keymap, "Ctrl+PgUp")), "nav.parent");
        assert_eq!(command_id(&resolve_one(&keymap, "Ctrl+PgDn")), "nav.enter");
        assert_eq!(command_id(&resolve_one(&keymap, "Ctrl+R")), "nav.refresh");
        assert_eq!(command_id(&resolve_one(&keymap, "Ctrl+U")), "panel.swap");
        assert_eq!(command_id(&resolve_one(&keymap, "Ctrl+T")), "tab.new");
        assert_eq!(command_id(&resolve_one(&keymap, "Ctrl+W")), "tab.close");
    }

    /// keymap spec, "TC selection bindings resolve" scenario.
    #[test]
    fn tc_selection_bindings_resolve() {
        let keymap = default_keymap().expect("load");
        assert_eq!(command_id(&resolve_one(&keymap, "Insert")), "select.toggle");
        assert_eq!(
            command_id(&resolve_one(&keymap, "Space")),
            "select.toggle_size"
        );
        assert_eq!(command_id(&resolve_one(&keymap, "Ctrl+A")), "select.all");
        assert_eq!(command_id(&resolve_one(&keymap, "Num +")), "select.pattern");
        assert_eq!(
            command_id(&resolve_one(&keymap, "Num -")),
            "select.pattern_deselect"
        );
        assert_eq!(command_id(&resolve_one(&keymap, "Num *")), "select.invert");
    }

    /// §7.2 deviations: documented, not accidental.
    #[test]
    fn documented_deviations_resolve_to_their_helm_meaning() {
        let keymap = default_keymap().expect("load");
        assert_eq!(
            command_id(&resolve_one(&keymap, "Ctrl+F")),
            "nav.quick_filter"
        );
        assert_eq!(command_id(&resolve_one(&keymap, "Ctrl+P")), "palette.open");
    }

    /// Group 4 P3 audit fix: the two pane-targeted commands resolve at
    /// both their chords, each carrying the pane that disambiguates them.
    #[test]
    fn pane_targeted_commands_resolve_both_chords_with_distinct_args() {
        let keymap = default_keymap().expect("load");

        assert_eq!(
            resolve_one(&keymap, "Alt+F1"),
            Resolution::Command {
                id: "panel.drive_menu".to_string(),
                args: serde_json::json!({"pane": "left"}),
            }
        );
        assert_eq!(
            resolve_one(&keymap, "Alt+F2"),
            Resolution::Command {
                id: "panel.drive_menu".to_string(),
                args: serde_json::json!({"pane": "right"}),
            }
        );
        assert_eq!(
            resolve_one(&keymap, "Ctrl+Left"),
            Resolution::Command {
                id: "nav.open_in_other_pane".to_string(),
                args: serde_json::json!({"pane": "left"}),
            }
        );
        assert_eq!(
            resolve_one(&keymap, "Ctrl+Right"),
            Resolution::Command {
                id: "nav.open_in_other_pane".to_string(),
                args: serde_json::json!({"pane": "right"}),
            }
        );
    }

    /// Group 5 follow-up: the four sort chords resolve to `view.sort`,
    /// each carrying its own `key` argument.
    #[test]
    fn sort_chords_resolve_to_view_sort_with_distinct_key_args() {
        let keymap = default_keymap().expect("load");

        for (chord, key) in [
            ("Ctrl+F3", "Name"),
            ("Ctrl+F4", "Ext"),
            ("Ctrl+F5", "Mtime"),
            ("Ctrl+F6", "Size"),
        ] {
            assert_eq!(
                resolve_one(&keymap, chord),
                Resolution::Command {
                    id: "view.sort".to_string(),
                    args: serde_json::json!({"key": key}),
                },
                "{chord} must resolve to view.sort with key={key}"
            );
        }
    }

    /// Group 5 follow-up: tab switching chords resolve, wrapping semantics
    /// live in `Workspace::next_tab`/`prev_tab`, not the keymap.
    #[test]
    fn tab_switching_chords_resolve() {
        let keymap = default_keymap().expect("load");
        assert_eq!(command_id(&resolve_one(&keymap, "Ctrl+Tab")), "tab.next");
        assert_eq!(
            command_id(&resolve_one(&keymap, "Ctrl+Shift+Tab")),
            "tab.prev"
        );
    }

    /// Group 5 follow-up: cursor movement chords resolve to their commands.
    #[test]
    fn cursor_movement_chords_resolve() {
        let keymap = default_keymap().expect("load");
        assert_eq!(command_id(&resolve_one(&keymap, "Up")), "cursor.up");
        assert_eq!(command_id(&resolve_one(&keymap, "Down")), "cursor.down");
        assert_eq!(command_id(&resolve_one(&keymap, "Home")), "cursor.first");
        assert_eq!(command_id(&resolve_one(&keymap, "End")), "cursor.last");
        assert_eq!(command_id(&resolve_one(&keymap, "PgUp")), "cursor.page_up");
        assert_eq!(
            command_id(&resolve_one(&keymap, "PgDn")),
            "cursor.page_down"
        );
    }

    /// The coordinator's explicit constraint: `Ctrl+PgUp`/`Ctrl+PgDn` must
    /// stay bound to `nav.parent`/`nav.enter` — adding the UNMODIFIED
    /// `PgUp`/`PgDn` chords for cursor paging must not have touched them.
    #[test]
    fn ctrl_pgup_pgdn_are_unchanged_by_the_new_bare_pgup_pgdn_bindings() {
        let keymap = default_keymap().expect("load");
        assert_eq!(command_id(&resolve_one(&keymap, "Ctrl+PgUp")), "nav.parent");
        assert_eq!(command_id(&resolve_one(&keymap, "Ctrl+PgDn")), "nav.enter");
        assert_eq!(command_id(&resolve_one(&keymap, "PgUp")), "cursor.page_up");
        assert_eq!(
            command_id(&resolve_one(&keymap, "PgDn")),
            "cursor.page_down"
        );
    }

    #[test]
    fn history_list_is_bound_at_alt_down() {
        let keymap = default_keymap().expect("load");
        assert_eq!(
            command_id(&resolve_one(&keymap, "Alt+Down")),
            "nav.history_list"
        );
    }

    #[test]
    fn hotlist_add_has_no_default_chord() {
        let keymap = default_keymap().expect("load");
        // No chord in the shipped map should target hotlist.add at all —
        // it only appears from inside the Ctrl+D popup, per catalog.rs.
        assert!(
            keymap
                .bindings()
                .all(|(_, binding)| binding.command != "hotlist.add"),
            "hotlist.add must not have a default chord"
        );
    }

    /// Task 4.6: a committed snapshot of every command id and its
    /// default binding(s) — deliberately just `command -> chord [args]`,
    /// not titles/categories (those churn cosmetically and would make the
    /// gate noisy enough to rubber-stamp). Sorted by (command, chord) so
    /// the diff is stable and easy to audit line by line against
    /// `docs/ARCHITECTURE.md` §7.1.
    #[test]
    fn default_bindings_snapshot() {
        let keymap = default_keymap().expect("load");

        let mut lines: Vec<String> = keymap
            .bindings()
            .map(|(seq, binding)| {
                let chord = display_sequence(seq);
                if binding.args.is_null() {
                    format!("{} -> {chord}", binding.command)
                } else {
                    format!("{} -> {chord} {}", binding.command, binding.args)
                }
            })
            .collect();
        lines.sort();

        insta::assert_snapshot!(lines.join("\n"));
    }
}
