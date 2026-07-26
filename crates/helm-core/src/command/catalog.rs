//! The Phase-2A command metadata catalog (Tasks 3.5 + 3.6): every
//! navigation, pane, tab, history, hotlist, and selection command this
//! phase names, registered as **metadata only**.
//!
//! # Why no handlers here
//! Every command below dispatches to workspace state (`Workspace`, `Tab`,
//! selection sets) that doesn't exist until group 5 — or, for the
//! selection commands, group 6. This module is the deliberate,
//! `forge defer add --task 3.5` deferral recorded for this session: ids,
//! titles, categories, argument schemas, and default bindings are real and
//! final — renaming one later breaks group 9's snapshot — but
//! [`phase2a_commands`] returns bare [`CommandMeta`] values. Nothing in
//! this crate builds a [`crate::Registry`] from them outside `#[cfg(test)]`
//! (see `registry.rs`'s module docs), so there is no production path from
//! any id below to a running handler: not until group 5's workspace
//! handlers, group 7's `Command::Execute`, and group 8's `helm-cli
//! commands` subcommand all exist.
//!
//! # Bindings
//! Default bindings follow `docs/ARCHITECTURE.md` §7: the Total Commander
//! table (§7.1) and the two documented deviations (§7.2) — `nav.quick_filter`
//! (`Ctrl+F`, was FTP connect) and `palette.open` (`Ctrl+P`, was copy path).
//! Chord *parsing* is group 4's job; see [`super::meta::CommandMeta`]'s
//! `default_binding` field doc.
//!
//! # Group 4 P3 audit fixes
//! A coordinator audit against §7.1 found this catalog missing two rows and
//! under-binding three chords that are alternates for existing commands.
//! Fixed here (metadata only — group 4's keymap is the chord authority):
//! - `panel.drive_menu` — the `Alt+F1`/`Alt+F2` row had no command at all.
//! - `nav.history_list` — `Alt+Down` (the directory history *list*) is
//!   distinct from `nav.history_back`/`nav.history_forward` (`Alt+Left`/
//!   `Alt+Right`), which were already correct.
//! - `nav.open_in_other_pane` now takes [`super::args::PaneArgs`] instead of
//!   [`super::args::NoArgs`]: §7.1's `Ctrl+Left`/`Ctrl+Right` row is one
//!   command targeting a pane, not a no-args command bound only at
//!   `Ctrl+Right`. `panel.drive_menu` takes the same argument for
//!   `Alt+F1`/`Alt+F2`. `default_binding` stays a single representative
//!   chord for each (`Alt+F1`, `Ctrl+Right`) — group 4's keymap binds both
//!   chords, with the pane argument that disambiguates them.
//! - `Ctrl+PgUp`/`Ctrl+PgDn` (alternates for `nav.parent`/`nav.enter`) need
//!   no catalog change — `default_binding` is a single display string, and
//!   the keymap layer binds the extra chords straight to the existing ids.
//!
//! `hotlist.add` has no default binding: TC's `Ctrl+D` opens the hotlist
//! popup as a whole (`hotlist.go` below); adding an entry happens from
//! inside that popup rather than via its own top-level chord.
//!
//! File operations (copy/move/delete/rename/mkdir) are out of scope for
//! this change and MUST NOT appear here — see
//! `no_file_operation_command_is_registered` below, and the
//! `command-registry` spec's "Phase-2A command coverage" requirement.

use super::args::{HotlistTargetArgs, NoArgs, PaneArgs, PatternArgs};
use super::meta::{Category, CommandId, CommandMeta};

/// Every command this phase registers. Order here is presentation-only —
/// [`crate::Registry::enumerate`] sorts by id regardless.
pub fn phase2a_commands() -> Vec<CommandMeta> {
    vec![
        // --- Panel ---------------------------------------------------
        CommandMeta::new::<NoArgs>(
            CommandId::new("panel.switch"),
            "Switch Active Pane",
            Category::Panel,
            Some("Tab"),
        ),
        CommandMeta::new::<NoArgs>(
            CommandId::new("panel.swap"),
            "Swap Panes",
            Category::Panel,
            Some("Ctrl+U"),
        ),
        // `Alt+F1`/`Alt+F2` (§7.1): the drive/mount menu for the left/right
        // pane — one command, disambiguated by `PaneArgs`. The only
        // user-facing consumer of the drive enumeration groups 1 and 2
        // built; without this command that capability reaches no user.
        CommandMeta::new::<PaneArgs>(
            CommandId::new("panel.drive_menu"),
            "Drive / Mount Menu",
            Category::Panel,
            Some("Alt+F1"),
        ),
        // --- Navigation ------------------------------------------------
        CommandMeta::new::<NoArgs>(
            CommandId::new("nav.enter"),
            "Enter Directory or Archive",
            Category::Navigation,
            Some("Enter"),
        ),
        CommandMeta::new::<NoArgs>(
            CommandId::new("nav.parent"),
            "Go to Parent Directory",
            Category::Navigation,
            Some("Backspace"),
        ),
        CommandMeta::new::<NoArgs>(
            CommandId::new("nav.root"),
            "Go to Root Directory",
            Category::Navigation,
            Some("Ctrl+\\"),
        ),
        CommandMeta::new::<NoArgs>(
            CommandId::new("nav.refresh"),
            "Refresh Pane",
            Category::Navigation,
            Some("Ctrl+R"),
        ),
        // `Ctrl+Left`/`Ctrl+Right` (§7.1): open the dir under cursor in the
        // left/right pane — one command, disambiguated by `PaneArgs`
        // (mirrors `panel.drive_menu` above).
        CommandMeta::new::<PaneArgs>(
            CommandId::new("nav.open_in_other_pane"),
            "Open Under Cursor in Other Pane",
            Category::Navigation,
            Some("Ctrl+Right"),
        ),
        CommandMeta::new::<PatternArgs>(
            CommandId::new("nav.quick_filter"),
            "Quick Filter",
            Category::Navigation,
            Some("Ctrl+F"),
        ),
        // --- Tabs --------------------------------------------------------
        CommandMeta::new::<NoArgs>(
            CommandId::new("tab.new"),
            "New Tab",
            Category::Tabs,
            Some("Ctrl+T"),
        ),
        CommandMeta::new::<NoArgs>(
            CommandId::new("tab.close"),
            "Close Tab",
            Category::Tabs,
            Some("Ctrl+W"),
        ),
        // --- History -------------------------------------------------
        // `Alt+Down` (§7.1): the directory history *list* for the active
        // pane — distinct from back/forward below, which step through it.
        CommandMeta::new::<NoArgs>(
            CommandId::new("nav.history_list"),
            "Directory History: Show List",
            Category::History,
            Some("Alt+Down"),
        ),
        CommandMeta::new::<NoArgs>(
            CommandId::new("nav.history_back"),
            "Directory History: Back",
            Category::History,
            Some("Alt+Left"),
        ),
        CommandMeta::new::<NoArgs>(
            CommandId::new("nav.history_forward"),
            "Directory History: Forward",
            Category::History,
            Some("Alt+Right"),
        ),
        // --- Hotlist -----------------------------------------------------
        CommandMeta::new::<NoArgs>(
            CommandId::new("hotlist.add"),
            "Add Current Directory to Hotlist",
            Category::Hotlist,
            None,
        ),
        CommandMeta::new::<HotlistTargetArgs>(
            CommandId::new("hotlist.go"),
            "Go to Hotlist Entry",
            Category::Hotlist,
            Some("Ctrl+D"),
        ),
        // --- Palette -------------------------------------------------
        CommandMeta::new::<NoArgs>(
            CommandId::new("palette.open"),
            "Command Palette",
            Category::Palette,
            Some("Ctrl+P"),
        ),
        // --- Selection (group 6 implements behavior; same deferral
        // rationale as navigation above) -------------------------------
        CommandMeta::new::<NoArgs>(
            CommandId::new("select.toggle"),
            "Toggle Selection and Advance",
            Category::Selection,
            Some("Insert"),
        ),
        CommandMeta::new::<NoArgs>(
            CommandId::new("select.toggle_size"),
            "Toggle Selection and Compute Size",
            Category::Selection,
            Some("Space"),
        ),
        CommandMeta::new::<PatternArgs>(
            CommandId::new("select.pattern"),
            "Select by Pattern",
            Category::Selection,
            Some("Num +"),
        ),
        CommandMeta::new::<PatternArgs>(
            CommandId::new("select.pattern_deselect"),
            "Deselect by Pattern",
            Category::Selection,
            Some("Num -"),
        ),
        CommandMeta::new::<NoArgs>(
            CommandId::new("select.invert"),
            "Invert Selection",
            Category::Selection,
            Some("Num *"),
        ),
        CommandMeta::new::<NoArgs>(
            CommandId::new("select.all"),
            "Select All",
            Category::Selection,
            Some("Ctrl+A"),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    /// Load the full catalog into a real [`Registry`] — the same
    /// integration path group 4's keymap loader will use to validate
    /// bindings, exercised here with a unit dispatch context since nothing
    /// in this group ever dispatches through it.
    fn build_registry() -> Registry<()> {
        let mut registry = Registry::<()>::new();
        for meta in phase2a_commands() {
            registry
                .register_meta(meta)
                .expect("catalog ids must be unique");
        }
        registry
    }

    #[test]
    fn catalog_registers_without_duplicate_ids() {
        let registry = build_registry();
        assert_eq!(registry.enumerate().len(), phase2a_commands().len());
    }

    /// command-registry spec, "Phase-2A command coverage" scenario: exact
    /// ids named there, plus every selection command this phase registers.
    #[test]
    fn coverage_scenario_ids_are_all_present() {
        let registry = build_registry();
        let ids: std::collections::HashSet<&str> =
            registry.enumerate().iter().map(|m| m.id.as_str()).collect();

        for expected in [
            "panel.switch",
            "nav.enter",
            "nav.parent",
            "nav.root",
            "nav.refresh",
            "tab.new",
            "tab.close",
            "nav.history_back",
            "nav.history_list",
            "panel.swap",
            "panel.drive_menu",
            "nav.open_in_other_pane",
            "nav.quick_filter",
            "select.toggle",
            "select.toggle_size",
            "select.pattern",
            "select.pattern_deselect",
            "select.invert",
            "select.all",
        ] {
            assert!(
                ids.contains(expected),
                "missing required command id `{expected}`"
            );
        }
    }

    /// command-registry spec, "Phase-2A command coverage" scenario: no file
    /// copy/move/delete/mkdir command is present.
    #[test]
    fn no_file_operation_command_is_registered() {
        let registry = build_registry();
        let ids: Vec<&str> = registry.enumerate().iter().map(|m| m.id.as_str()).collect();

        for id in &ids {
            assert!(
                !id.starts_with("file."),
                "file operations are out of scope for this change, found `{id}`"
            );
        }
        for verb in ["copy", "move", "delete", "mkdir", "rename"] {
            assert!(
                !ids.iter().any(|id| id.contains(verb)),
                "found a file-operation-shaped command id containing `{verb}`: {ids:?}"
            );
        }
    }

    #[test]
    fn pattern_taking_commands_do_not_use_the_no_args_schema() {
        let registry = build_registry();
        let enumerated = registry.enumerate();
        let no_args_schema =
            schemars::gen::SchemaGenerator::default().into_root_schema_for::<NoArgs>();

        for id in [
            "nav.quick_filter",
            "select.pattern",
            "select.pattern_deselect",
        ] {
            let meta = enumerated
                .iter()
                .find(|m| m.id.as_str() == id)
                .unwrap_or_else(|| panic!("`{id}` missing from the catalog"));
            assert_ne!(
                meta.args_schema, no_args_schema,
                "`{id}` must take a pattern argument, not NoArgs"
            );
        }
    }

    #[test]
    fn hotlist_go_schema_names_its_target_field() {
        let registry = build_registry();
        let enumerated = registry.enumerate();
        let meta = enumerated
            .iter()
            .find(|m| m.id.as_str() == "hotlist.go")
            .expect("hotlist.go missing from the catalog");
        let rendered = serde_json::to_string(&meta.args_schema).expect("schema serializes");
        assert!(
            rendered.contains("\"name\""),
            "hotlist.go's schema must mention its `name` field, got {rendered}"
        );
    }

    #[test]
    fn hotlist_add_has_no_default_binding() {
        let registry = build_registry();
        let meta = registry
            .enumerate()
            .into_iter()
            .find(|m| m.id.as_str() == "hotlist.add")
            .expect("hotlist.add missing from the catalog");
        assert_eq!(meta.default_binding, None);
    }

    /// Group 4 P3 audit fix: `panel.drive_menu` and `nav.open_in_other_pane`
    /// must take a pane argument (`PaneArgs`), not `NoArgs` — otherwise
    /// `Alt+F1`/`Alt+F2` and `Ctrl+Left`/`Ctrl+Right` have no way to
    /// disambiguate which pane they target.
    #[test]
    fn pane_targeted_commands_use_the_pane_args_schema() {
        let registry = build_registry();
        let enumerated = registry.enumerate();
        let pane_args_schema =
            schemars::gen::SchemaGenerator::default().into_root_schema_for::<PaneArgs>();
        let no_args_schema =
            schemars::gen::SchemaGenerator::default().into_root_schema_for::<NoArgs>();

        for id in ["panel.drive_menu", "nav.open_in_other_pane"] {
            let meta = enumerated
                .iter()
                .find(|m| m.id.as_str() == id)
                .unwrap_or_else(|| panic!("`{id}` missing from the catalog"));
            assert_ne!(
                meta.args_schema, no_args_schema,
                "`{id}` must take a pane argument, not NoArgs"
            );
            assert_eq!(
                meta.args_schema, pane_args_schema,
                "`{id}` must use the shared PaneArgs schema"
            );
        }
    }

    /// Group 4 P3 audit fix: `nav.history_list` (`Alt+Down`) is a distinct
    /// command from `nav.history_back`/`nav.history_forward` — the §7.1 row
    /// the catalog was missing.
    #[test]
    fn history_list_is_distinct_from_back_and_forward() {
        let registry = build_registry();
        let enumerated = registry.enumerate();
        let meta = enumerated
            .iter()
            .find(|m| m.id.as_str() == "nav.history_list")
            .expect("nav.history_list missing from the catalog");
        assert_eq!(meta.category, Category::History);
        assert_eq!(meta.default_binding, Some("Alt+Down"));
    }
}
