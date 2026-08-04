//! Integration tests for `helm-cli workspace` locations list/open (Phase 5
//! Tier 1 / tasks 3.1): injectable drive fixtures so CI never needs a real
//! NAS, `query locations` surfaces ids/labels via `Query::Locations` /
//! `handle_query` (same wire as desktop), and `locations.open` moves the
//! pane path (asserted via `query path`).
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn helm_cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
}

fn write_drives_fixture(path: &Path, entries: &[(&str, &str, &str)]) {
    let mut items = Vec::new();
    for (root, label, kind) in entries {
        items.push(serde_json::json!({
            "root": root,
            "label": label,
            "kind": kind,
        }));
    }
    fs::write(
        path,
        serde_json::to_string_pretty(&serde_json::Value::Array(items)).expect("json"),
    )
    .expect("write drives fixture");
}

fn run_workspace_script(root: &Path, drives_fixture: &Path, script: &str) -> Output {
    // Path must not exist yet — an empty NamedTempFile would be treated as a
    // present store and open_from_session would fall back to VFS `/`.
    let session_dir = tempfile::tempdir().expect("session store dir");
    let session_path = session_dir.path().join("session.toml");
    let mut child = helm_cli()
        .arg("workspace")
        .arg("--root")
        .arg(root)
        .arg("--session-store")
        .arg(&session_path)
        .arg("--drives-fixture")
        .arg(drives_fixture)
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

fn fixture_tree() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = dir.path().join("home");
    let nas = dir.path().join("mnt").join("nas");
    fs::create_dir_all(&home).expect("home");
    fs::create_dir_all(&nas).expect("nas");
    fs::write(home.join("marker-home.txt"), b"home").expect("home marker");
    fs::write(nas.join("marker-nas.txt"), b"nas").expect("nas marker");
    let fixture = dir.path().join("drives.json");
    write_drives_fixture(
        &fixture,
        &[
            (home.to_str().expect("utf8 home"), "home", "system"),
            (nas.to_str().expect("utf8 nas"), "nas", "network"),
        ],
    );
    (dir, home, nas, fixture)
}

/// `query locations` must print injected ids/labels/kinds/roots through
/// `Query::Locations` / `handle_query` — not an empty success from a
/// discarded `locations.list` command result, and not a
/// `Workspace::list_locations` bypass that skips the wire query.
#[test]
fn query_locations_lists_injected_fixture_ids_and_labels() {
    let (_dir, home, nas, fixture) = fixture_tree();
    let output = run_workspace_script(&home, &fixture, "query locations\n");
    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("kind=network") && stdout.contains("label=nas"),
        "expected network nas location in:\n{stdout}"
    );
    assert!(
        stdout.contains("kind=system") && stdout.contains("label=home"),
        "expected system home location in:\n{stdout}"
    );
    let nas_disp = nas.to_string_lossy();
    assert!(
        stdout.contains(nas_disp.as_ref()),
        "expected nas root {nas_disp} in:\n{stdout}"
    );
}

/// Product loop: list → open network location → pane path is the NAS root
/// and its listing shows the fixture marker (domain side effects).
#[test]
fn locations_open_moves_pane_path_to_injected_network_root() {
    let (_dir, home, nas, fixture) = fixture_tree();
    let nas_disp = nas.to_string_lossy().into_owned();

    let list = run_workspace_script(&home, &fixture, "query locations\n");
    assert!(
        list.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&list.stderr)
    );
    let stdout = String::from_utf8_lossy(&list.stdout);
    let nas_line = stdout
        .lines()
        .find(|l| l.contains("label=nas") && l.contains("kind=network"))
        .unwrap_or_else(|| panic!("missing nas location line in:\n{stdout}"));
    let id = nas_line
        .split_whitespace()
        .find_map(|tok| tok.strip_prefix("id="))
        .unwrap_or_else(|| panic!("missing id= in {nas_line}"));

    let script = format!(
        "exec locations.open {{\"id\":\"{id}\",\"pane\":\"left\"}}\n\
         query path left\n\
         query window left\n"
    );
    let output = run_workspace_script(&home, &fixture, &script);
    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(
        out.lines().any(|l| l == format!("path: {nas_disp}")
            || l == format!("path: {}", nas_disp.trim_end_matches('/'))),
        "expected path: {nas_disp} in:\n{out}"
    );
    assert!(
        out.lines()
            .any(|l| l == "marker-nas.txt" || l.starts_with("marker-nas.txt\t")),
        "expected nas listing marker in:\n{out}"
    );
    assert!(
        !out.lines()
            .any(|l| l == "marker-home.txt" || l.starts_with("marker-home.txt\t")),
        "home marker must not appear after open; got:\n{out}"
    );
}
