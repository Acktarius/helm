#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::{json, Value};

fn settings(store: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
        .args(["settings", "--store"])
        .arg(store)
        .args(args)
        .output()
        .unwrap()
}

fn success(output: Output) -> Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn preview_reports_the_change_without_touching_the_store() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("settings.toml");
    let original = b"version = 1\n# Keep this exact file during a dry run.\n";
    fs::write(&store, original).unwrap();
    let modified = fs::metadata(&store).unwrap().modified().unwrap();

    let shown = success(settings(&store, &["show", "--json", "--dry-run"]));
    assert_eq!(shown["find"]["use_system_index"], "off");
    assert_eq!(shown["safety"]["confirm_trash"], true);
    assert_eq!(shown["vcs"]["git"], false);
    for (field, input, before, value) in [
        ("find.use_system_index", "auto", json!("off"), json!("auto")),
        ("ui.pane_split_percent", "65", json!(50), json!(65)),
        ("safety.confirm_trash", "false", json!(true), json!(false)),
        ("vcs.git", "false", json!(false), json!(false)),
    ] {
        let preview = success(settings(
            &store,
            &["set", field, input, "--dry-run", "--json"],
        ));
        assert_eq!(
            preview,
            json!({"field": field, "before": before, "value": value, "dry_run": true})
        );
    }
    assert_eq!(fs::read(&store).unwrap(), original);
    assert_eq!(fs::metadata(&store).unwrap().modified().unwrap(), modified);

    let written = success(settings(
        &store,
        &["set", "find.use_system_index", "auto", "--json"],
    ));
    assert_eq!(written["value"], "auto");
    assert_eq!(written["dry_run"], false);
    let shown = success(settings(&store, &["show", "--json"]));
    assert_eq!(shown["find"]["use_system_index"], "auto");

    let missing = dir.path().join("missing.toml");
    let output = settings(
        &missing,
        &["set", "find.use_system_index", "auto", "--dry-run"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("off -> auto"));
    assert!(!missing.exists());
}

#[test]
fn rejected_index_defaults_return_a_typed_error_and_fix() {
    let dir = tempfile::tempdir().unwrap();
    let store = dir.path().join("settings.toml");
    let key = "find.use_system_index";
    for (input, dry_run) in [("require", true), ("garbage", false)] {
        let mut args = vec!["set", key, input];
        if dry_run {
            args.push("--dry-run");
        }
        let human = settings(&store, &args);
        assert_eq!(human.status.code(), Some(1));
        let human = String::from_utf8_lossy(&human.stderr);
        assert!(
            human.contains("SettingsInvalidChoice") && human.contains(key),
            "{human}"
        );
        assert!(human.contains("off or auto"), "{human}");
        args.push("--json");
        let error = settings(&store, &args);
        assert_eq!(error.status.code(), Some(1));
        let error: Value = serde_json::from_slice(&error.stderr).unwrap();
        assert_eq!(error["kind"], "SettingsInvalidChoice");
        assert_eq!(error["target"], key);
        assert!(error["action"].as_str().unwrap().contains("off or auto"));
        assert!(!store.exists());
    }
}
