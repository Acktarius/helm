//! workspace-find-redesign 7.1: `helm-cli workspace` drives the saved-search
//! store — `exec find.saved.save|rename|delete`, `query saved-searches` and
//! `query saved-search <JSON name>` — against `--saved-searches-store`.
//!
//! The expected draft is what core's own validation makes of the saved
//! arguments (`FindStartArgs::saved_criteria().draft()`), never a hand-typed
//! copy; the active search is compared through `query find-status` before
//! and after.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::{json, Value};

fn fixture_tree() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    for relative in [
        "logs/a.log",
        "logs/deep/b.log",
        "docs/readme.md",
        "docs/notes.txt",
    ] {
        let path = dir.path().join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        fs::write(path, "text").expect("file");
    }
    dir
}

/// Run one workspace process over `script`; stdout, stderr and success.
fn run_script(root: &Path, stores: &Path, script: &[String]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_helm-cli"))
        .arg("workspace")
        .arg("--root")
        .arg(root)
        .arg("--session-store")
        .arg(stores.join("session.toml"))
        .arg("--hotlist-store")
        .arg(stores.join("hotlist.toml"))
        .arg("--saved-searches-store")
        .arg(stores.join("saved-searches.json"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("helm-cli workspace spawns");
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        for line in script {
            writeln!(stdin, "{line}").expect("write directive");
        }
    }
    child.wait_with_output().expect("workspace exits")
}

fn records(stdout: &str, prefix: &str) -> Vec<Value> {
    stdout
        .lines()
        .filter_map(|line| line.strip_prefix(prefix))
        .map(|json| serde_json::from_str(json).expect("record is JSON"))
        .collect()
}

/// `path` as the workspace names it (a virtual path display).
fn vpath(path: &Path) -> String {
    let canonical = fs::canonicalize(path).expect("canonicalize");
    helm_vfs::VPath::from_os_path(&canonical)
        .expect("virtual path")
        .display()
}

fn saved_criteria(root: &Path) -> Value {
    let docs = vpath(&root.join("docs"));
    let logs = vpath(&root.join("logs"));
    json!({
        "roots": [{ "path": docs }, { "path": logs }],
        "name": "*.md; *.txt",
        "content": "text",
        "content_mode": "not_contains",
        "extension_groups": ["documents"],
        "modified": { "kind": "range", "from": "2026-01-01", "to": "2026-12-31", "timezone": "local" },
        "hidden": "exclude",
        "max_depth": 3,
        "exclude_files": ["*.bak"],
        "exclude_folders": ["deep"]
    })
}

fn expected_draft(criteria: &Value) -> Value {
    let args: helm_core::FindStartArgs =
        serde_json::from_value(criteria.clone()).expect("fixture args");
    serde_json::to_value(
        args.saved_criteria()
            .expect("fixture criteria are valid")
            .draft(),
    )
    .expect("draft json")
}

#[test]
fn workspace_saves_lists_loads_renames_and_deletes_without_touching_the_search() {
    let tree = fixture_tree();
    let stores = tempfile::tempdir().expect("stores");
    let criteria = saved_criteria(tree.path());
    let find_root = vpath(&tree.path().join("logs"));

    let first = run_script(
        tree.path(),
        stores.path(),
        &[
            format!(
                "exec find.start {}",
                json!({ "name": "*.log", "root": find_root })
            ),
            "query find-status".to_owned(),
            format!(
                "exec find.saved.save {}",
                json!({ "name": "Docs without text", "criteria": criteria })
            ),
            "query saved-searches".to_owned(),
            "query saved-search \"docs WITHOUT text\"".to_owned(),
            "query find-status".to_owned(),
        ],
    );
    let stdout = String::from_utf8_lossy(&first.stdout);
    assert!(
        first.status.success(),
        "stdout:\n{stdout}\nstderr:\n{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let statuses = records(&stdout, "find-status: ");
    assert_eq!(statuses.len(), 2, "{stdout}");
    assert_eq!(statuses[0]["total"], json!(2), "both logs were found");
    assert_eq!(
        statuses[0], statuses[1],
        "saving and loading must leave the active search as it was"
    );
    assert_eq!(
        records(&stdout, "saved-searches: "),
        [json!({ "name": "Docs without text", "scope": "custom" })]
    );
    let loaded = records(&stdout, "saved-search: ");
    assert_eq!(loaded.len(), 1, "{stdout}");
    assert_eq!(loaded[0]["name"], json!("Docs without text"));
    assert_eq!(loaded[0]["criteria"], expected_draft(&criteria));
    assert_eq!(loaded[0]["roots"], json!(["available", "available"]));

    // A second process reads the same store; rename and delete persist.
    let second = run_script(
        tree.path(),
        stores.path(),
        &[
            format!(
                "exec find.saved.rename {}",
                json!({ "name": "docs without text", "new_name": "Docs" })
            ),
            "query saved-search \"Docs\"".to_owned(),
            format!("exec find.saved.delete {}", json!({ "name": "DOCS" })),
            "query saved-searches".to_owned(),
        ],
    );
    let stdout = String::from_utf8_lossy(&second.stdout);
    assert!(
        second.status.success(),
        "stdout:\n{stdout}\nstderr:\n{}",
        String::from_utf8_lossy(&second.stderr)
    );
    let renamed = records(&stdout, "saved-search: ");
    assert_eq!(renamed[0]["name"], json!("Docs"));
    assert_eq!(renamed[0]["criteria"], expected_draft(&criteria));
    assert!(records(&stdout, "saved-searches: ").is_empty(), "{stdout}");
    let document: Value = serde_json::from_str(
        &fs::read_to_string(stores.path().join("saved-searches.json")).expect("store file"),
    )
    .expect("store JSON");
    assert_eq!(document, json!({ "version": 1, "searches": [] }));
}

#[test]
fn a_duplicate_name_fails_typed_and_keeps_the_saved_entry() {
    let tree = fixture_tree();
    let stores = tempfile::tempdir().expect("stores");
    let criteria = saved_criteria(tree.path());
    let save = format!(
        "exec find.saved.save {}",
        json!({ "name": "Docs", "criteria": criteria })
    );
    let first = run_script(tree.path(), stores.path(), std::slice::from_ref(&save));
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let before = fs::read(stores.path().join("saved-searches.json")).expect("store file");

    let duplicate = run_script(
        tree.path(),
        stores.path(),
        &[format!(
            "exec find.saved.save {}",
            json!({ "name": " docs ", "criteria": { "name": "*.rs" } })
        )],
    );
    let stderr = String::from_utf8_lossy(&duplicate.stderr);
    assert!(!duplicate.status.success(), "a duplicate name must fail");
    assert!(stderr.contains("SavedSearchNameTaken"), "{stderr}");
    assert_eq!(
        fs::read(stores.path().join("saved-searches.json")).expect("store file"),
        before
    );
}
