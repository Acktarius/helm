use std::path::Path;
use std::process::{Command, Output};

#[allow(clippy::expect_used)] // Shared test helper.
fn managed(config: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_helm-cli"))
        .args(["managed", "--config-dir"])
        .arg(config)
        .args(args)
        .output()
        .expect("run helm-cli managed")
}

#[allow(clippy::expect_used)] // Shared test helper.
fn json(output: Output) -> serde_json::Value {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("managed command JSON")
}

#[test]
fn adoption_requires_explicit_replacement_of_an_invalid_note() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().canonicalize().unwrap();
    let config = base.join("config");
    let root = base.join("root");
    let folder = root.join("job");
    std::fs::create_dir_all(&folder).unwrap();
    json(managed(
        &config,
        &[
            "config",
            "add-root",
            "scratch",
            "--path",
            root.to_str().unwrap(),
            "--mode",
            "observe",
            "--json",
        ],
    ));
    let note = folder.join(".helm-lease.json");
    let invalid = br#"{"schema":"helm.lease/v2","arbitrary":1}"#;
    std::fs::write(&note, invalid).unwrap();
    let report = json(managed(&config, &["report", "--json"]));
    let row = &report["roots"][0]["folders"][0];
    assert_eq!(row["state"], "invalid");
    let reason = row["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|value| {
            value
                .as_str()
                .filter(|reason| reason.contains("helm.lease/v2"))
        })
        .unwrap();
    assert!(
        reason.contains(".helm-lease.json") && reason.contains("--replace"),
        "{reason}"
    );
    let adopt = [
        "adopt",
        folder.to_str().unwrap(),
        "--kind",
        "scratch",
        "--json",
    ];
    let rejected = managed(&config, &adopt);
    assert!(!rejected.status.success());
    let stderr = String::from_utf8_lossy(&rejected.stderr);
    assert!(
        stderr.contains(".helm-lease.json") && stderr.contains("--replace"),
        "{stderr}"
    );
    assert_eq!(std::fs::read(&note).unwrap(), invalid);
    let preview = json(managed(
        &config,
        &[adopt.as_slice(), &["--replace", "--dry-run"]].concat(),
    ));
    assert_eq!(preview["replacesInvalidLease"], true);
    assert_eq!(preview["lease"]["schema"], "helm.lease/v1");
    assert_eq!(std::fs::read(&note).unwrap(), invalid);
    let adopted = json(managed(
        &config,
        &[adopt.as_slice(), &["--replace"]].concat(),
    ));
    assert_eq!(adopted["state"], "bound");
    let fresh: serde_json::Value = serde_json::from_slice(&std::fs::read(&note).unwrap()).unwrap();
    assert_eq!(fresh["schema"], "helm.lease/v1");
    assert!(fresh.get("arbitrary").is_none());
}

#[cfg(windows)]
#[test]
fn user_pin_survives_windows_case_only_rename() {
    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("config");
    let root = temp.path().join("root");
    let old = root.join("Job");
    let renamed = root.join("job");
    std::fs::create_dir_all(&old).unwrap();
    json(managed(
        &config,
        &[
            "config",
            "add-root",
            "scratch",
            "--path",
            root.to_str().unwrap(),
            "--mode",
            "observe",
            "--json",
        ],
    ));
    json(managed(
        &config,
        &[
            "adopt",
            old.to_str().unwrap(),
            "--kind",
            "scratch",
            "--json",
        ],
    ));
    json(managed(&config, &["pin", old.to_str().unwrap(), "--json"]));
    std::fs::rename(&old, &renamed).unwrap();
    let report = json(managed(&config, &["report", "--json"]));
    let folder = &report["roots"][0]["folders"][0];
    assert!(folder["path"].as_str().unwrap().ends_with("job"));
    assert_eq!(folder["state"], "bound");
    assert_eq!(folder["pins"], serde_json::json!(["user"]));
    assert!(folder["retainUntil"].is_null());
    json(managed(
        &config,
        &["unpin", renamed.to_str().unwrap(), "--json"],
    ));
    let report = json(managed(&config, &["report", "--json"]));
    assert_eq!(
        report["roots"][0]["folders"][0]["pins"],
        serde_json::json!([])
    );
}

#[test]
fn empty_config_enrolls_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let config = temp.path().join("config");
    let report = json(managed(&config, &["report", "--json"]));
    assert_eq!(report["roots"], serde_json::json!([]));
    assert!(!config.exists());
}

#[test]
fn descriptions_cover_each_setting_in_plain_language() {
    let temp = tempfile::tempdir().unwrap();
    let description = json(managed(temp.path(), &["describe", "--json"]));
    let records = description.as_array().unwrap();
    for id in [
        "version",
        "policy.max_retain_days",
        "root.id",
        "root.mode",
        "paths.<id>",
        "kind.id",
        "kind.retain_days",
        "pin.path",
        "pin.identity",
    ] {
        let record = records
            .iter()
            .find(|setting| setting["id"] == id)
            .unwrap_or_else(|| panic!("missing {id}"));
        for field in ["label", "description", "allowedValues", "default"] {
            assert!(
                record[field].as_str().is_some_and(|text| !text.is_empty()),
                "{id} {field}"
            );
        }
    }
}

#[test]
fn enroll_create_copy_pin_and_adopt_through_cli() {
    let temp = tempfile::tempdir().unwrap();
    // macOS may spell its temporary directory through the /var symlink.
    let base = temp.path().canonicalize().unwrap();
    let root = base.join("folders");
    let config = base.join("config");
    let portable = config.join("managed.toml");
    let local = config.join("managed.local.toml");
    std::fs::create_dir(&root).unwrap();
    let add = [
        "config",
        "add-root",
        "scratch",
        "--path",
        root.to_str().unwrap(),
        "--mode",
        "allocate",
        "--json",
    ];
    let preview = json(managed(&config, &[add.as_slice(), &["--dry-run"]].concat()));
    assert_eq!(preview["dryRun"], true);
    assert_eq!(preview["files"][0]["file"], "managed.toml");
    assert_eq!(preview["files"][0]["after"]["root"][0]["id"], "scratch");
    assert_eq!(preview["files"][1]["file"], "managed.local.toml");
    assert!(preview["files"][1]["after"]["paths"]["scratch"].is_string());
    assert!(!config.exists());
    json(managed(&config, &add));
    let oversized_reason = "x".repeat(16 * 1024);
    let rejected_new = managed(&config, &["new", "scratch", "--why", &oversized_reason]);
    assert!(!rejected_new.status.success());
    assert!(String::from_utf8_lossy(&rejected_new.stderr).contains("16 KiB"));
    assert!(std::fs::read_dir(&root).unwrap().next().is_none());
    let before = [
        std::fs::read(&portable).unwrap(),
        std::fs::read(&local).unwrap(),
    ];
    let sub = root.join("sub");
    std::fs::create_dir(&sub).unwrap();
    let rejected = managed(
        &config,
        &[
            "config",
            "add-root",
            "inside",
            "--path",
            sub.to_str().unwrap(),
            "--mode",
            "observe",
            "--json",
        ],
    );
    assert!(!rejected.status.success());
    let error = String::from_utf8_lossy(&rejected.stderr);
    for term in [
        "managed.local.toml",
        "paths.inside",
        "scratch",
        "inside",
        "overlap",
        "Fix",
    ] {
        assert!(error.contains(term), "{error}");
    }
    assert_eq!(
        before,
        [
            std::fs::read(&portable).unwrap(),
            std::fs::read(&local).unwrap()
        ]
    );
    json(managed(
        &config,
        &[
            "config",
            "add-kind",
            "bench",
            "--retain-days",
            "3",
            "--json",
        ],
    ));
    let created = managed(&config, &["new", "scratch", "--why", "parser repro"]);
    assert!(
        created.status.success(),
        "{}",
        String::from_utf8_lossy(&created.stderr)
    );
    let path = String::from_utf8(created.stdout).unwrap().trim().to_owned();
    let path = Path::new(&path);
    assert!(path.is_absolute() && path.is_dir());
    assert!(path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .contains("-parser-repro-"));
    let lease: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path.join(".helm-lease.json")).unwrap()).unwrap();
    assert_eq!(lease["kind"], "scratch");
    assert_eq!(lease["reason"], "parser repro");
    let copy = root.join("copied");
    std::fs::create_dir(&copy).unwrap();
    std::fs::copy(path.join(".helm-lease.json"), copy.join(".helm-lease.json")).unwrap();
    let external = root.join("external");
    std::fs::create_dir(&external).unwrap();
    std::fs::write(external.join(".helm-lease.json"), br#"{"schema":"helm.lease/v1","kind":"bench","producer":"runner","created":"2026-12-03T08:00:00Z","future":{"key":true}}"#).unwrap();
    let pinned = json(managed(
        &config,
        &["new", "scratch", "--why", "pinned", "--json"],
    ));
    let pinned_path = pinned["path"].as_str().unwrap();
    json(managed(
        &config,
        &["pin", pinned_path, "--dry-run", "--json"],
    ));
    let before_pin = json(managed(&config, &["report", "--json"]));
    assert!(before_pin["roots"][0]["folders"]
        .as_array()
        .unwrap()
        .iter()
        .all(|folder| folder["pins"] == serde_json::json!([])));
    json(managed(&config, &["pin", pinned_path, "--json"]));
    json(managed(
        &config,
        &["adopt", sub.to_str().unwrap(), "--kind", "bench", "--json"],
    ));
    let report = json(managed(&config, &["report", "--root", "scratch", "--json"]));
    let folders = report["roots"][0]["folders"].as_array().unwrap();
    let record = |name| {
        folders
            .iter()
            .find(|folder| {
                folder["path"]
                    .as_str()
                    .is_some_and(|p| Path::new(p).ends_with(name))
            })
            .unwrap()
    };
    let copied = record("copied");
    assert_eq!(copied["state"], "path-mismatch");
    assert!(copied["reasons"][0]
        .as_str()
        .unwrap()
        .contains("path-mismatch"));
    let adopted = record("sub");
    assert_eq!(adopted["kind"], "bench");
    assert_eq!(adopted["state"], "bound");
    assert_ne!(adopted["retainUntil"], serde_json::Value::Null);
    let external_record = record("external");
    assert_eq!(external_record["state"], "unbound");
    assert_eq!(external_record["kind"], "bench");
    assert_eq!(external_record["retainUntil"], "2026-12-06T08:00:00+00:00");
    assert!(external_record["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .any(|reason| reason
            .as_str()
            .unwrap()
            .contains("cannot tell whether this folder was copied")));
    let rebound = json(managed(
        &config,
        &[
            "adopt",
            external.to_str().unwrap(),
            "--kind",
            "scratch",
            "--json",
        ],
    ));
    assert_eq!(rebound["state"], "bound");
    assert_eq!(rebound["kind"], "scratch");
    let rewritten: serde_json::Value =
        serde_json::from_slice(&std::fs::read(external.join(".helm-lease.json")).unwrap()).unwrap();
    assert_eq!(rewritten["path"], rebound["path"]);
    assert_eq!(rewritten["future"], serde_json::json!({"key":true}));
    let rebound_copy = json(managed(
        &config,
        &[
            "adopt",
            copy.to_str().unwrap(),
            "--kind",
            "scratch",
            "--json",
        ],
    ));
    assert_eq!(rebound_copy["state"], "bound");
    let pinned = folders
        .iter()
        .find(|folder| folder["path"] == pinned_path)
        .unwrap();
    assert_eq!(pinned["pins"], serde_json::json!(["user"]));
    assert!(pinned["retainUntil"].is_null());
    json(managed(&config, &["unpin", pinned_path, "--json"]));
    json(managed(
        &config,
        &["config", "set", "paths.scratch", "unset", "--json"],
    ));
    assert_eq!(
        json(managed(&config, &["report", "--json"]))["roots"][0]["dormant"],
        true
    );
    json(managed(
        &config,
        &["config", "remove-kind", "bench", "--json"],
    ));
    json(managed(
        &config,
        &["config", "remove-root", "scratch", "--json"],
    ));
    assert_eq!(
        json(managed(&config, &["config", "validate", "--json"]))["valid"],
        true
    );
    assert_eq!(
        json(managed(&config, &["config", "show", "--json"]))["effective"]["roots"],
        serde_json::json!([])
    );
}
