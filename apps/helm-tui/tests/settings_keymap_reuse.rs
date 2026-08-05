//! phase-7 group-7 review, finding I-1 (the "reuse, don't invent a second
//! mechanism" half): `ShellState::open` must compose its keymap from the
//! SAME settings store it resolves via `HELM_SETTINGS_FILE` for
//! `[safety]`/`[panel]`, not let the keymap composer resolve its own,
//! independent copy of the platform default `settings.toml` regardless of
//! that override.
//!
//! Discriminating fixture: `[keymap] preset = "vanilla-tc"` rebinds `Ctrl+F`
//! away from Helm's own shipped meaning (`keymap/presets.rs`,
//! `vanilla_tc_restores_ctrl_f_to_its_tc_meaning`). If the TUI's keymap
//! composition were still reading the ambient platform-default file instead
//! of the `HELM_SETTINGS_FILE` override this test sets, `Ctrl+F` would keep
//! resolving to Helm's own meaning — a fixture that only checked "some
//! overlay applied" could not tell "read our override" from "read some
//! other file that happens to also set no preset".

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::Path;
use std::str::FromStr;
use std::sync::Mutex;

use helm_core::Chord;
use helm_tui::settings_file::SETTINGS_FILE_ENV;
use helm_tui::ShellState;
use tempfile::TempDir;

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn restore(key: &str, previous: Option<std::ffi::OsString>) {
    match previous {
        Some(value) => std::env::set_var(key, value),
        None => std::env::remove_var(key),
    }
}

fn workspace_fixture() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("a.txt"), b"a").expect("write");
    dir
}

fn open_with_settings(root: &Path, settings: &Path) -> ShellState {
    let previous = std::env::var_os(SETTINGS_FILE_ENV);
    std::env::set_var(SETTINGS_FILE_ENV, settings);
    let state = ShellState::open(root).expect("shell must open");
    restore(SETTINGS_FILE_ENV, previous);
    state
}

fn resolved_command_id(state: &ShellState, chord_text: &str) -> String {
    let chord = Chord::from_str(chord_text).expect("chord must parse");
    state.with_workspace(|_, _, keymap| match keymap.resolver().feed(chord) {
        helm_core::Resolution::Command { id, .. } => id,
        other => panic!("expected a bound command for {chord_text}, got {other:?}"),
    })
}

#[test]
fn vanilla_tc_preset_from_the_env_overridden_settings_file_changes_the_composed_keymap() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let fixture = workspace_fixture();
    let settings_dir = tempfile::tempdir().expect("settings dir");
    let settings_path = settings_dir.path().join("settings.toml");
    std::fs::write(
        &settings_path,
        "version = 1\n[keymap]\npreset = \"vanilla-tc\"\n",
    )
    .expect("write settings.toml");

    // Helm's own shipped meaning, read straight off the shipped default map
    // (never hardcoded, never through a second `ShellState::open` that
    // would itself depend on the real machine's `settings.toml`).
    let helm_default_meaning = {
        let chord = Chord::from_str("Ctrl+F").expect("chord must parse");
        let default = helm_core::default_keymap().expect("shipped default must load");
        match default.resolver().feed(chord) {
            helm_core::Resolution::Command { id, .. } => id,
            other => panic!("expected Ctrl+F bound in the shipped default, got {other:?}"),
        }
    };

    let state = open_with_settings(fixture.path(), &settings_path);
    let tc_meaning = resolved_command_id(&state, "Ctrl+F");

    assert_ne!(
        tc_meaning, helm_default_meaning,
        "Ctrl+F under the HELM_SETTINGS_FILE-selected vanilla-tc preset must differ \
         from Helm's own default meaning — otherwise the override was never read"
    );
}
