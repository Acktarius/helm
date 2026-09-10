//! Product-loop coverage for the pane state this change adds: pending-cut
//! rows, Restore-previous-selection availability, and the bounded outcome a
//! completed operation reports (`pane-operation-reconciliation`, task 2.4).
//!
//! `AGENTS.md` P2 — "if it can't be driven via `helm-cli`, it isn't finished".
//! Everything here goes through the real CLI binary over stdin directives, so
//! each new field has a frontend that reads it, not just a producer.
//!
//! Every expected value is derived from the fixture in code: names come from
//! the files this test writes, and the copied set is the same list the copy
//! directive was built from.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn helm_cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
}

/// A root holding `names` plus an empty `dst/` directory to copy into.
fn fixture(names: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    for (n, name) in names.iter().enumerate() {
        fs::write(dir.path().join(name), vec![b'x'; 16 + n]).expect("fixture file");
    }
    fs::create_dir(dir.path().join("dst")).expect("destination directory");
    dir
}

fn run(root: &Path, script: &str) -> Output {
    // Every ambient store pinned inside the fixture: a developer's real
    // saved connections would otherwise be dialled during startup.
    let stores = tempfile::tempdir().expect("store dir");
    let mut child = helm_cli()
        .arg("workspace")
        .arg("--root")
        .arg(root)
        .arg("--session-store")
        .arg(stores.path().join("session.toml"))
        .arg("--connections-store")
        .arg(stores.path().join("connections.toml"))
        .arg("--settings-store")
        .arg(stores.path().join("settings.toml"))
        .arg("--hotlist-store")
        .arg(stores.path().join("hotlist.toml"))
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

fn stdout_of(output: &Output) -> String {
    assert!(
        output.status.success(),
        "helm-cli failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).expect("stdout is UTF-8")
}

/// Every `<prefix>: …` line in directive order, prefix stripped.
fn records<'a>(stdout: &'a str, prefix: &str) -> Vec<&'a str> {
    let tag = format!("{prefix}: ");
    stdout
        .lines()
        .filter_map(|line| line.strip_prefix(tag.as_str()))
        .collect()
}

fn json(line: &str) -> serde_json::Value {
    serde_json::from_str(line).unwrap_or_else(|e| panic!("{line:?} must be JSON: {e}"))
}

/// Pending-cut is observable from `helm-cli`, is not the selection, and ends
/// when the frontend that owns the OS clipboard reports the offer lost.
#[test]
fn pending_cut_is_observable_and_ends_when_the_offer_is_lost() {
    let names = ["alpha.txt", "beta.txt"];
    let dir = fixture(&names);

    let output = run(
        dir.path(),
        "exec select.pattern {\"pattern\":\"*.txt\"}\n\
         exec file.clipboard_cut\n\
         query pending-cut left\n\
         query selection left\n\
         exec file.clipboard_offer_lost\n\
         query pending-cut left\n\
         query selection left\n",
    );
    let stdout = stdout_of(&output);

    let pending = records(&stdout, "pending-cut");
    let selection = records(&stdout, "selection");
    let expected = names.join(" ");
    assert_eq!(
        pending,
        vec![expected.as_str(), "(none)"],
        "the staged rows are pending until the offer is lost\n{stdout}"
    );
    assert_eq!(
        selection,
        vec![expected.as_str(), expected.as_str()],
        "neither staging nor losing the offer is a selection change\n{stdout}"
    );
    for name in names {
        assert!(
            dir.path().join(name).exists(),
            "a staged Cut moves nothing; {name} must still be here"
        );
    }
}

/// A completed copy clears its source marks, makes Restore previous selection
/// available, and reports a bounded outcome naming the job — all three
/// readable from `helm-cli`, which is what makes them testable at all.
#[test]
fn a_completed_copy_reports_its_outcome_and_offers_a_restore() {
    let names = ["alpha.txt", "beta.txt"];
    let dir = fixture(&names);
    let sources: Vec<String> = names
        .iter()
        .map(|name| {
            dir.path()
                .join(name)
                .to_str()
                .expect("fixture paths are UTF-8")
                .to_owned()
        })
        .collect();
    let destination = dir
        .path()
        .join("dst")
        .to_str()
        .expect("fixture paths are UTF-8")
        .to_owned();
    let submit = serde_json::json!({
        "SubmitJob": {
            "submission": { "Copy": { "sources": sources, "destination": destination } },
            "conflict": "Fail",
            "error": "Continue",
        }
    });

    let script = format!(
        "exec select.pattern {{\"pattern\":\"*.txt\"}}\n\
         query restore-previous left\n\
         query reconciliation left\n\
         command {submit}\n\
         query window left\n\
         query selection left\n\
         query restore-previous left\n\
         query reconciliation left\n\
         exec select.restore_previous\n\
         query selection left\n"
    );
    let output = run(dir.path(), &script);
    let stdout = stdout_of(&output);

    assert_eq!(
        records(&stdout, "restore-previous"),
        vec!["unavailable", "available"],
        "nothing has been copied yet, and then a completed copy leaves a \
         restorable selection\n{stdout}"
    );

    let reconciliations = records(&stdout, "reconciliation");
    assert_eq!(reconciliations.len(), 2);
    assert_eq!(
        reconciliations[0], "(none)",
        "no operation has completed yet\n{stdout}"
    );
    let report = json(reconciliations[1]);
    assert_eq!(report["outcome"], serde_json::Value::from("Applied"));
    assert_eq!(
        report["succeeded"],
        serde_json::Value::from(names.len() as u64),
        "every copied source is proven succeeded\n{stdout}"
    );
    assert_eq!(report["retained"], serde_json::Value::from(0u64));
    assert_eq!(
        report["cleared"],
        serde_json::Value::from(names.len() as u64)
    );
    assert_eq!(
        report["cursor_outcome"],
        serde_json::Value::from("Unaffected"),
        "a copy leaves its sources where they are, so it owes the cursor no \
         landing — anything else tells the reader a clean copy is unsettled\n{stdout}"
    );
    assert!(
        report["job"].as_u64().is_some_and(|job| job > 0),
        "the report names the job whose outcomes stay discoverable\n{stdout}"
    );

    let selection = records(&stdout, "selection");
    let expected = names.join(" ");
    assert_eq!(
        selection,
        vec!["(none)", expected.as_str()],
        "the copy cleared the marks, and restore put exactly them back\n{stdout}"
    );

    for name in names {
        assert!(
            dir.path().join("dst").join(name).exists(),
            "{name} must really have been copied"
        );
    }
}

/// Task 2.4b, gap 1, from the product loop: a Cut addressed at a row stages
/// THAT row's offer, even though the cursor is on another one — the headless
/// twin of a desktop context-menu Cut on a non-cursor row.
///
/// The row index is read out of the pane's own window first, so nothing here
/// assumes how the fixture happens to sort.
#[test]
fn a_clipboard_cut_addressed_at_a_row_stages_that_row_not_the_cursor() {
    let names = ["alpha.txt", "beta.txt"];
    let dir = fixture(&names);

    // Pass one: learn the view order from the pane itself.
    let listing = stdout_of(&run(dir.path(), "query window left\n"));
    let rows: Vec<&str> = listing
        .lines()
        .filter_map(|line| line.split('\t').next())
        .filter(|name| names.contains(name))
        .collect();
    assert_eq!(
        rows.len(),
        names.len(),
        "the fixture files must all be in view\n{listing}"
    );
    let index_of = |wanted: &str| {
        listing
            .lines()
            .filter_map(|line| line.split('\t').next())
            .position(|name| name == wanted)
            .unwrap_or_else(|| panic!("{wanted} must be in view\n{listing}"))
    };
    let cursor_row = rows[0].to_owned();
    let addressed_row = rows[1].to_owned();
    assert_ne!(cursor_row, addressed_row);
    let cursor_index = index_of(&cursor_row);
    let addressed_index = index_of(&addressed_row);

    // Pass two: the cursor on one row, the Cut addressed at the other.
    let script = format!(
        "exec cursor.to {{\"index\":{cursor_index}}}\n\
         query cursor left\n\
         exec file.clipboard_cut {{\"fallback_index\":{addressed_index}}}\n\
         query pending-cut left\n\
         query selection left\n\
         query cursor left\n"
    );
    let output = run(dir.path(), &script);
    let stdout = stdout_of(&output);

    assert_eq!(
        records(&stdout, "cursor"),
        vec![cursor_row.as_str(), cursor_row.as_str()],
        "the cursor stays where it was; the address is not a cursor move\n{stdout}"
    );
    assert_eq!(
        records(&stdout, "pending-cut"),
        vec![addressed_row.as_str()],
        "the addressed row is the one the offer holds pending\n{stdout}"
    );
    assert_eq!(
        records(&stdout, "selection"),
        vec!["(none)"],
        "addressing a row is not marking it\n{stdout}"
    );
    for name in names {
        assert!(
            dir.path().join(name).exists(),
            "a staged Cut moves nothing; {name} must still be here"
        );
    }
}
