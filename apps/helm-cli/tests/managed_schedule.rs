#![allow(clippy::unwrap_used)] // Test fixture setup and assertions.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn managed(config: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_helm-cli"));
    command.args(["managed", "--config-dir"]).arg(config);
    command
}

fn stdout(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn write_expired_session(root: &Path, name: &str, session: &str, ended: Option<&str>) -> PathBuf {
    let folder = root.join(name);
    fs::create_dir(&folder).unwrap();
    let canonical = folder.canonicalize().unwrap();
    let mut lease = serde_json::json!({
        "schema": "helm.lease/v1",
        "kind": "tmp",
        "producer": "product-loop-test",
        "created": "2000-01-01T00:00:00Z",
        "path": canonical,
        "session": session,
    });
    if let Some(ended) = ended {
        lease["ended"] = serde_json::json!(ended);
    }
    fs::write(
        folder.join(".helm-lease.json"),
        serde_json::to_vec(&lease).unwrap(),
    )
    .unwrap();
    fs::write(folder.join("data.txt"), format!("data-{name}")).unwrap();
    folder
}

#[test]
fn schedule_print_emits_user_scoped_definition_without_installing() {
    let dir = tempfile::tempdir().unwrap();
    let plain = stdout(
        managed(dir.path())
            .args(["schedule", "print"])
            .output()
            .unwrap(),
    );
    assert!(
        plain.contains("Nothing was installed."),
        "plain schedule print should confirm nothing was installed:\n{plain}"
    );
    assert!(
        plain.contains("run-scheduled"),
        "schedule print must target managed run-scheduled:\n{plain}"
    );

    let json_text = stdout(
        managed(dir.path())
            .args(["schedule", "print", "--json"])
            .output()
            .unwrap(),
    );
    let value: serde_json::Value = serde_json::from_str(&json_text).unwrap();
    assert_eq!(value["userScope"], serde_json::Value::Bool(true));
    let definition = value["definition"].as_str().unwrap();
    assert!(definition.contains("managed") && definition.contains("run-scheduled"));
    #[cfg(windows)]
    {
        assert!(definition.contains("<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>"));
        assert!(definition.contains("<RunLevel>LeastPrivilege</RunLevel>"));
        assert!(definition.contains("<LogonType>InteractiveToken</LogonType>"));
    }
    #[cfg(target_os = "macos")]
    {
        assert!(definition.contains("<key>StartCalendarInterval</key>"));
        assert!(definition.contains("<key>KeepAlive</key>"));
    }
    #[cfg(target_os = "linux")]
    {
        assert!(
            definition.contains("Persistent=true")
                || definition.contains("# helm-managed-folders-check")
        );
    }
}

#[test]
fn run_scheduled_default_and_opt_in_policy() {
    let temp = tempfile::tempdir().unwrap();
    let config_dir = temp.path().join("config");
    let root = temp.path().join("managed");
    fs::create_dir(&root).unwrap();

    stdout(
        managed(&config_dir)
            .args([
                "config", "add-root", "scratch", "--mode", "observe", "--path",
            ])
            .arg(&root)
            .output()
            .unwrap(),
    );

    let closed = write_expired_session(
        &root,
        "closed-expired",
        "sess-closed",
        Some("2000-01-01T02:00:00Z"),
    );
    let open = write_expired_session(&root, "open-expired", "sess-open", None);

    // 1. Default policy: writes last-report.json and changes nothing on disk.
    let default_json = stdout(
        managed(&config_dir)
            .args(["run-scheduled", "--json"])
            .output()
            .unwrap(),
    );
    let default_report: serde_json::Value = serde_json::from_str(&default_json).unwrap();
    assert_eq!(default_report["readyToQuarantineCount"], 2);
    assert!(default_report["readyToQuarantineBytes"].as_u64().unwrap() > 0);
    assert_eq!(default_report["quarantinedCount"], 0);
    assert_eq!(default_report["purgedCount"], 0);
    assert!(closed.join("data.txt").is_file());
    assert!(open.join("data.txt").is_file());
    assert!(!root.join(".helm-quarantine").exists());
    let persisted: serde_json::Value =
        serde_json::from_slice(&fs::read(config_dir.join("last-report.json")).unwrap()).unwrap();
    assert_eq!(persisted, default_report);

    // 2. Opt in to auto_quarantine + low_free_space threshold above real volume capacity.
    let portable_path = config_dir.join("managed.toml");
    let portable = fs::read_to_string(&portable_path).unwrap();
    let opted_in = format!(
        "{portable}\nauto_quarantine = true\nquarantine_days = 0\nlow_free_space_bytes = 999999999999999999\n"
    );
    fs::write(&portable_path, opted_in).unwrap();

    let quarantine_json = stdout(
        managed(&config_dir)
            .args(["run-scheduled", "--json"])
            .output()
            .unwrap(),
    );
    let quarantine_report: serde_json::Value = serde_json::from_str(&quarantine_json).unwrap();
    assert_eq!(
        quarantine_report["quarantinedCount"], 1,
        "{quarantine_report:#}"
    );
    assert!(quarantine_report["quarantinedBytes"].as_u64().unwrap() > 0);
    assert_eq!(quarantine_report["purgedCount"], 0);
    assert_eq!(quarantine_report["readyToQuarantineCount"], 1);
    assert!(
        !closed.exists(),
        "closed expired session must be quarantined"
    );
    assert!(
        open.join("data.txt").is_file(),
        "open expired session must never be auto-quarantined"
    );
    assert!(root.join(".helm-quarantine").is_dir());

    let skipped = quarantine_report["openSessionsSkipped"].as_array().unwrap();
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0]["session"], "sess-open");
    assert!(skipped[0]["reason"]
        .as_str()
        .unwrap()
        .to_lowercase()
        .contains("still open"));

    let low_space = quarantine_report["lowFreeSpace"].as_array().unwrap();
    assert_eq!(low_space.len(), 1);
    assert_eq!(low_space[0]["root"], "scratch");
    assert!(
        low_space[0]["freeBytes"].as_u64().unwrap()
            < low_space[0]["thresholdBytes"].as_u64().unwrap()
    );

    // 3. Opt in to auto_purge (with quarantine_days = 0) and verify the quarantined folder is purged.
    let with_purge = format!(
        "{}\nauto_purge = true\n",
        fs::read_to_string(&portable_path).unwrap()
    );
    fs::write(&portable_path, with_purge).unwrap();

    let purge_json = stdout(
        managed(&config_dir)
            .args(["run-scheduled", "--json"])
            .output()
            .unwrap(),
    );
    let purge_report: serde_json::Value = serde_json::from_str(&purge_json).unwrap();
    assert_eq!(purge_report["purgedCount"], 1, "{purge_report:#}");
    assert!(purge_report["purgedBytes"].as_u64().unwrap() > 0);
    assert!(
        open.join("data.txt").is_file(),
        "open session still untouched after auto_purge"
    );

    // Persisted last-report.json matches latest output.
    let latest_persisted: serde_json::Value =
        serde_json::from_slice(&fs::read(config_dir.join("last-report.json")).unwrap()).unwrap();
    assert_eq!(latest_persisted, purge_report);
}

#[test]
fn schedule_print_and_config_loop() {
    let temp = tempfile::tempdir().unwrap();
    let config_dir = temp.path().join("config");
    let root = temp.path().join("managed");
    fs::create_dir(&root).unwrap();

    // describe exposes all schedule & automatic option records with consequence text.
    let describe_json = stdout(
        managed(&config_dir)
            .args(["describe", "--json"])
            .output()
            .unwrap(),
    );
    let described: Vec<serde_json::Value> = serde_json::from_str(&describe_json).unwrap();
    for id in [
        "schedule.daily",
        "root.<id>.auto_quarantine",
        "root.<id>.auto_purge",
        "root.<id>.low_free_space_bytes",
    ] {
        assert!(
            described.iter().any(|item| item["id"] == id),
            "describe missing {id}"
        );
    }

    stdout(
        managed(&config_dir)
            .args([
                "config", "add-root", "scratch", "--mode", "observe", "--path",
            ])
            .arg(&root)
            .output()
            .unwrap(),
    );

    // config show exposes schedule status.
    let show_json = stdout(
        managed(&config_dir)
            .args(["config", "show", "--json"])
            .output()
            .unwrap(),
    );
    let shown: serde_json::Value = serde_json::from_str(&show_json).unwrap();
    assert!(shown["schedule"]["installed"].is_boolean());

    // low_free_space_bytes supports dry-run, set, and reset.
    let dry_run = stdout(
        managed(&config_dir)
            .args([
                "config",
                "set",
                "root.scratch.low_free_space_bytes",
                "10G",
                "--dry-run",
                "--json",
            ])
            .output()
            .unwrap(),
    );
    let dry_val: serde_json::Value = serde_json::from_str(&dry_run).unwrap();
    assert_eq!(dry_val["dryRun"], true);

    stdout(
        managed(&config_dir)
            .args([
                "config",
                "set",
                "root.scratch.low_free_space_bytes",
                "10G",
                "--json",
            ])
            .output()
            .unwrap(),
    );
    let after_set: serde_json::Value = serde_json::from_str(&stdout(
        managed(&config_dir)
            .args(["config", "show", "--json"])
            .output()
            .unwrap(),
    ))
    .unwrap();
    assert_eq!(
        after_set["effective"]["roots"][0]["lowFreeSpaceBytes"],
        10u64 * 1024 * 1024 * 1024
    );

    stdout(
        managed(&config_dir)
            .args([
                "config",
                "reset",
                "root.scratch.low_free_space_bytes",
                "--json",
            ])
            .output()
            .unwrap(),
    );

    // Direct schedule.daily edit via config set is refused with guidance to managed schedule.
    let sched_err = managed(&config_dir)
        .args(["config", "set", "schedule.daily", "true"])
        .output()
        .unwrap();
    assert!(!sched_err.status.success());
    assert!(String::from_utf8_lossy(&sched_err.stderr).contains("managed schedule"));

    // If Check daily is not installed on this machine, config set auto_quarantine must refuse
    // through the real ManagedStore::edit_config -> schedule_state() path.
    if shown["schedule"]["installed"] == serde_json::Value::Bool(false) {
        let gate_err = managed(&config_dir)
            .args([
                "config",
                "set",
                "root.scratch.auto_quarantine",
                "true",
                "--yes",
            ])
            .output()
            .unwrap();
        assert!(!gate_err.status.success());
        assert!(
            String::from_utf8_lossy(&gate_err.stderr).contains("Check daily"),
            "expected Check daily gate error, got: {}",
            String::from_utf8_lossy(&gate_err.stderr)
        );
    }
}
