//! Integration tests for `helm-cli workspace` (Tasks 8.1/8.2): a real
//! `Workspace` driven by newline-delimited `exec`/`query` directives read
//! from stdin, asserted on domain side effects (window contents, tab
//! independence, history) — never on a string merely having been printed.
//!
//! Same rationale as `tests/ls_local.rs`/`tests/watch.rs` for the plain
//! `std::process::Command` (no `assert_cmd` dependency in this workspace)
//! and the crate-wide `expect`/`unwrap` allow (this file compiles as its own
//! integration-test binary, never linked into the shipped `helm-cli` binary).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn helm_cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
}

/// A fixture matching the change's own e2e fixture (`target/e2e-2a`): three
/// files of DISTINCT sizes at the root, plus a `sub` subdirectory with one
/// file whose name is disjoint from every root-level name — so a test that
/// asserts "tab A's window is exactly these names" can never accidentally
/// pass against tab B's contents by coincidence.
fn sample_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(dir.path().join("alpha.txt"), vec![0u8; 900]).expect("write alpha.txt");
    fs::write(dir.path().join("beta.txt"), vec![0u8; 10]).expect("write beta.txt");
    fs::write(dir.path().join("gamma.log"), vec![0u8; 400]).expect("write gamma.log");
    fs::create_dir(dir.path().join("sub")).expect("create sub");
    fs::write(dir.path().join("sub").join("inner.txt"), vec![0u8; 5]).expect("write inner.txt");
    dir
}

/// Run `helm-cli workspace --root <root>` with `script` on stdin, returning
/// the completed process output.
fn run_workspace_script(root: &Path, script: &str) -> Output {
    // Unique non-existent store path per spawn so a later process on the same
    // --root does not restore tabs from an earlier flush, and so we take the
    // missing-file → --root open path (not open_from_session on an empty file).
    let session_dir = tempfile::tempdir().expect("session store dir");
    let session_path = session_dir.path().join("session.toml");
    let mut child = helm_cli()
        .arg("workspace")
        .arg("--root")
        .arg(root)
        .arg("--session-store")
        .arg(&session_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("helm-cli workspace must spawn");
    child
        .stdin
        .take()
        .expect("stdin must be piped")
        .write_all(script.as_bytes())
        .expect("write script to stdin");
    child
        .wait_with_output()
        .expect("helm-cli workspace must run to completion")
}

/// Run `script` (expected to end in exactly one `query window` directive)
/// and return its printed entry names, in order — a clean, unambiguous
/// domain assertion target since nothing else in `script` prints a window.
/// (`query window` prints `name\tsize`; this strips the size column.)
fn window_lines(root: &Path, script: &str) -> Vec<String> {
    let output = run_workspace_script(root, script);
    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| {
            line.split_once('\t')
                .map(|(name, _)| name.to_owned())
                .unwrap_or_else(|| line.to_owned())
        })
        .collect()
}

/// helm-cli-ls-workspace-session spec, "Navigate and list through the CLI"
/// scenario: navigating a pane into a subdirectory and listing its window
/// prints exactly that subdirectory's entries.
#[test]
fn navigate_into_subdirectory_lists_exactly_its_entries() {
    let dir = sample_dir();
    let names = window_lines(
        dir.path(),
        "exec cursor.first\nexec nav.enter\nquery window left\n",
    );
    assert_eq!(
        names,
        vec!["inner.txt".to_owned()],
        "cursor.first lands on the only directory (`sub`, dirs sort first); \
         nav.enter must descend into it, and the window must be EXACTLY its \
         one file, not the root's contents"
    );
}

/// The mutation-testing guard the group brief calls out by name: two tabs on
/// DIFFERENT directories with DISJOINT contents must list independently.
/// Asserted as exact `Vec<String>` equality on two SEPARATE process runs
/// (not a single combined-output regex) so each window's contents are
/// unambiguous, plus an explicit disjointness check.
#[test]
fn two_tabs_on_different_paths_list_independently() {
    let dir = sample_dir();
    let prefix = "exec tab.new\nexec cursor.first\nexec nav.enter\n";

    let tab2_window = window_lines(dir.path(), &format!("{prefix}query window left\n"));
    assert_eq!(
        tab2_window,
        vec!["inner.txt".to_owned()],
        "the new (now active) tab must show `sub`'s own entry"
    );

    let tab1_window = window_lines(
        dir.path(),
        &format!("{prefix}exec tab.prev\nquery window left\n"),
    );
    assert_eq!(
        tab1_window,
        vec![
            "sub".to_owned(),
            "alpha.txt".to_owned(),
            "beta.txt".to_owned(),
            "gamma.log".to_owned(),
        ],
        "tab.prev must switch back to the ORIGINAL tab, still at the root, \
         with all four of its own entries — not tab 2's directory"
    );
    assert!(
        tab1_window.iter().all(|name| !tab2_window.contains(name)),
        "the two tabs' windows must share no entries: tab1={tab1_window:?}, tab2={tab2_window:?}"
    );
}

/// helm-cli-ls-workspace-session spec, "History is drivable" scenario:
/// navigating forward then back reports the previously visited directory —
/// asserted on the exact set of names, which for this fixture uniquely
/// identifies "back at the root" vs. "still in `sub`".
#[test]
fn history_back_returns_to_the_previous_directorys_exact_contents() {
    let dir = sample_dir();
    let names = window_lines(
        dir.path(),
        "exec cursor.first\nexec nav.enter\nexec nav.history_back\nquery window left\n",
    );
    assert_eq!(
        names,
        vec![
            "sub".to_owned(),
            "alpha.txt".to_owned(),
            "beta.txt".to_owned(),
            "gamma.log".to_owned(),
        ],
        "nav.history_back must return to the root directory's exact contents"
    );
}

/// `query tab-history` answers through `Query::TabHistory`: after entering
/// a subdirectory, the back stack holds the root path this fixture opened
/// at (captured via `query path` before the enter, so the expected value
/// comes from the same session's own path — not a hard-coded OS string).
#[test]
fn tab_history_query_reports_back_stack_after_enter() {
    let dir = sample_dir();
    let root_path_out = run_workspace_script(dir.path(), "query path left\n");
    assert!(
        root_path_out.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&root_path_out.stderr)
    );
    let root_line = String::from_utf8_lossy(&root_path_out.stdout);
    let root_path = root_line
        .trim()
        .strip_prefix("path: ")
        .unwrap_or_else(|| panic!("expected `path: …` line, got: {root_line:?}"));

    let output = run_workspace_script(
        dir.path(),
        "exec cursor.first\nexec nav.enter\nquery tab-history\n",
    );
    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    let expected_back = format!("back: {root_path}");
    assert_eq!(
        lines,
        vec![expected_back.as_str(), "forward: (none)"],
        "after entering `sub`, back must hold the root path and forward must be empty"
    );
}

/// `cursor.to` at a valid index really moves the cursor (the positive
/// counterpart to the out-of-range rejection test in
/// `tests/workspace_dispatch_errors.rs`) — asserted via `query cursor`.
#[test]
fn cursor_to_a_valid_index_moves_the_cursor_to_that_entry() {
    let dir = sample_dir();
    let output = run_workspace_script(
        dir.path(),
        "exec cursor.to {\"index\":1}\nquery cursor left\n",
    );
    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    // View order is dirs-first then name-ascending: index 0 = sub, index 1 = alpha.txt.
    assert_eq!(stdout.trim_end(), "cursor: alpha.txt");
}

/// `query cursor` on a freshly opened tab (no movement yet) reports absent,
/// not some default row.
#[test]
fn cursor_query_before_any_movement_reports_none() {
    let dir = sample_dir();
    let output = run_workspace_script(dir.path(), "query cursor left\n");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.trim_end(), "cursor: (none)");
}
