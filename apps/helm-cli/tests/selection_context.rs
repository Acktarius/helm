//! Product-loop coverage for `select.context_prepare` / `select.context_validate`
//! via helm-cli `exec`.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn helm_cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
}

fn sample_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(dir.path().join("alpha.txt"), vec![0u8; 50]).expect("write alpha.txt");
    fs::write(dir.path().join("bravo.txt"), vec![0u8; 10]).expect("write bravo.txt");
    fs::write(dir.path().join("charlie.log"), vec![0u8; 30]).expect("write charlie.log");
    fs::write(dir.path().join("echo.txt"), vec![0u8; 40]).expect("write echo.txt");
    dir
}

fn run_workspace_script(root: &Path, script: &str) -> Output {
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

fn names<I, S>(slice: I) -> BTreeSet<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    slice
        .into_iter()
        .map(|name| name.as_ref().to_owned())
        .collect()
}

fn parse_selection(stdout: &str) -> BTreeSet<String> {
    stdout
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("selection: "))
        .map(|rest| {
            if rest == "(none)" {
                BTreeSet::new()
            } else {
                rest.split(' ').map(str::to_owned).collect()
            }
        })
        .expect("selection record")
}

fn parse_context_scope(stdout: &str) -> serde_json::Value {
    let line = stdout
        .lines()
        .find(|line| line.starts_with("context-scope: "))
        .expect("context-scope record from exec select.context_prepare");
    serde_json::from_str(line.strip_prefix("context-scope: ").expect("prefix"))
        .expect("context-scope JSON")
}

fn parse_export_names(stdout: &str) -> BTreeSet<String> {
    let line = stdout
        .lines()
        .rev()
        .find(|line| line.starts_with("export: "))
        .expect("export record");
    let json: serde_json::Value =
        serde_json::from_str(line.strip_prefix("export: ").expect("prefix")).expect("export JSON");
    json["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|entry| entry["name"].as_str().expect("entry name").to_owned())
        .collect()
}

fn index_of(order: &[&str], name: &str) -> usize {
    order
        .iter()
        .position(|candidate| *candidate == name)
        .expect("fixture row must exist")
}

/// Visible order of this fixture under helm's default local listing (files,
/// name-asc). Expected names come from the files we wrote, not the brief.
/// The temp directory is not a root, so the parent entry is index 0.
fn fixture_order() -> [&'static str; 5] {
    ["..", "alpha.txt", "bravo.txt", "charlie.log", "echo.txt"]
}

#[test]
fn exec_prepare_on_a_marked_row_keeps_the_batch() {
    let dir = sample_dir();
    let order = fixture_order();
    let marked = names(["alpha.txt", "charlie.log"]);
    let charlie = index_of(&order, "charlie.log");
    let alpha = index_of(&order, "alpha.txt");
    let script = format!(
        "exec select.toggle_at {{\"index\":{alpha}}}\n\
         exec select.toggle_at {{\"index\":{charlie}}}\n\
         exec cursor.to {{\"index\":{charlie}}}\n\
         exec select.context_prepare\n\
         query selection left\n\
         query export left\n"
    );
    let output = run_workspace_script(dir.path(), &script);
    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let scope = parse_context_scope(&stdout);
    let selected = parse_selection(&stdout);
    assert_eq!(selected, marked);
    assert_eq!(
        scope["count"].as_u64().expect("count"),
        selected.len() as u64
    );
    assert_eq!(scope["name"].as_str(), Some("charlie.log"));
    assert!(scope["token"].as_u64().is_some());
    assert_eq!(parse_export_names(&stdout), marked);
}

#[test]
fn exec_prepare_on_an_unmarked_row_replaces_hidden_marks() {
    let dir = sample_dir();
    let order = fixture_order();
    let alpha = index_of(&order, "alpha.txt");
    let charlie = index_of(&order, "charlie.log");
    // A quick filter keeps the pinned parent entry at index 0.
    let filtered = ["..", "alpha.txt", "bravo.txt", "echo.txt"];
    let echo = index_of(&filtered, "echo.txt");
    let script = format!(
        "exec select.toggle_at {{\"index\":{alpha}}}\n\
         exec select.toggle_at {{\"index\":{charlie}}}\n\
         exec nav.quick_filter {{\"pattern\":\"*.txt\"}}\n\
         exec cursor.to {{\"index\":{echo}}}\n\
         exec select.context_prepare\n\
         query selection left\n\
         query export left\n\
         exec nav.quick_filter {{\"pattern\":\"\"}}\n\
         query selection left\n"
    );
    let output = run_workspace_script(dir.path(), &script);
    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let only_echo = names(["echo.txt"]);
    let scope = parse_context_scope(&stdout);
    let selections: Vec<BTreeSet<String>> = stdout
        .lines()
        .filter_map(|line| line.strip_prefix("selection: "))
        .map(|rest| {
            if rest == "(none)" {
                BTreeSet::new()
            } else {
                rest.split(' ').map(str::to_owned).collect()
            }
        })
        .collect();
    assert_eq!(selections, vec![only_echo.clone(), only_echo.clone()]);
    assert_eq!(
        scope["count"].as_u64().expect("count"),
        only_echo.len() as u64
    );
    assert_eq!(scope["name"].as_str(), Some("echo.txt"));
    assert_eq!(parse_export_names(&stdout), only_echo);
}

/// UX-15c: a menu dismissed without an action releases its scope, and the
/// marks prepare replaced come back. The first prepare in a fresh workspace
/// returns token 1 (asserted below), which the script then releases.
#[test]
fn exec_release_restores_the_marks_an_unmarked_prepare_replaced() {
    let dir = sample_dir();
    let order = fixture_order();
    let alpha = index_of(&order, "alpha.txt");
    let charlie = index_of(&order, "charlie.log");
    let echo = index_of(&order, "echo.txt");
    let script = format!(
        "exec select.toggle_at {{\"index\":{alpha}}}\n\
         exec select.toggle_at {{\"index\":{charlie}}}\n\
         exec cursor.to {{\"index\":{echo}}}\n\
         exec select.context_prepare\n\
         query selection left\n\
         exec select.context_release {{\"token\":1}}\n\
         query selection left\n"
    );
    let output = run_workspace_script(dir.path(), &script);
    assert!(
        output.status.success(),
        "stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(parse_context_scope(&stdout)["token"].as_u64(), Some(1));
    let selections: Vec<BTreeSet<String>> = stdout
        .lines()
        .filter_map(|line| line.strip_prefix("selection: "))
        .map(|rest| {
            if rest == "(none)" {
                BTreeSet::new()
            } else {
                rest.split(' ').map(str::to_owned).collect()
            }
        })
        .collect();
    assert_eq!(
        selections,
        vec![names(["echo.txt"]), names(["alpha.txt", "charlie.log"])]
    );
}
