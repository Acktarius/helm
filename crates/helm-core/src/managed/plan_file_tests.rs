use std::fs;
use std::path::Path;

use chrono::{DateTime, TimeDelta};
use helm_api::{ManagedConfigEdit, ManagedRootMode};
use serde_json::{json, Value};

use super::config::{LOCAL, PORTABLE};
use super::plan::{CheckName, CheckStatus, ProbeFacts, Verdict};
use super::{now, settings, CleanupPlan, ManagedStore, NeverTouchEdit};

#[test]
fn saved_plan_round_trips_records_revisions_and_changes_only_the_output() {
    let fixture = tempfile::tempdir().unwrap();
    let config_dir = fixture.path().join("config");
    let root = fixture.path().join("managed");
    let expired = root.join("expired");
    fs::create_dir_all(&expired).unwrap();
    fs::create_dir(root.join("unleased")).unwrap();
    fs::write(expired.join("data.txt"), b"keep these bytes").unwrap();
    fs::write(
        expired.join(".helm-lease.json"),
        serde_json::to_vec(&json!({
            "schema": "helm.lease/v1",
            "kind": "tmp",
            "producer": "plan-file-test",
            "created": (now() - TimeDelta::days(7)).to_rfc3339(),
            "path": dunce::canonicalize(&expired).unwrap(),
        }))
        .unwrap(),
    )
    .unwrap();
    let store = ManagedStore::at(&config_dir);
    store
        .edit_config(
            ManagedConfigEdit::AddRoot {
                id: "fixture".into(),
                mode: ManagedRootMode::Observe,
                path: Some(root.display().to_string()),
            },
            false,
        )
        .unwrap();
    store
        .edit_never_touch(
            NeverTouchEdit::Add {
                pattern: "EXPIRED".into(),
                local: true,
            },
            false,
        )
        .unwrap();

    let before = tree_digest(fixture.path());
    let plan = store.plan(Some("fixture"), None).unwrap();
    assert_eq!(tree_digest(fixture.path()), before);
    let output = fixture.path().join("plan.json");
    let saved = store
        .plan_with_probes(Some("fixture"), Some(&output), |_, _, _, _| ProbeFacts {
            walk: Err("The fixture walk is unavailable.".into()),
            processes: Err("The fixture process list is unavailable.".into()),
            git: Err("The fixture Git check is unavailable.".into()),
        })
        .unwrap();
    let data = fs::read(&output).unwrap();
    fs::remove_file(output).unwrap();
    assert_eq!(tree_digest(fixture.path()), before);
    let decoded: CleanupPlan = serde_json::from_slice(&data).unwrap();
    assert_eq!(decoded, saved);
    assert_eq!(decoded.config_revision, plan.config_revision);
    let portable = fs::read(config_dir.join(PORTABLE)).unwrap();
    let local = fs::read(config_dir.join(LOCAL)).unwrap();
    let prefix = (portable.len() as u64).to_le_bytes();
    let revision_input = [&prefix[..], portable.as_slice(), local.as_slice()].concat();
    assert_eq!(
        decoded.config_revision,
        blake3::hash(&revision_input).to_hex().to_string()
    );
    let created = DateTime::parse_from_rfc3339(&decoded.created).unwrap();
    let expires = DateTime::parse_from_rfc3339(&decoded.expires).unwrap();
    assert_eq!(expires - created, TimeDelta::hours(1));

    let schema: Value = serde_json::from_str(include_str!(
        "../../../../docs/schemas/helm-plan-v1.schema.json"
    ))
    .unwrap();
    let json: Value = serde_json::from_slice(&data).unwrap();
    assert_fields(&schema, &json);
    assert_eq!(json["schema"], schema["properties"]["schema"]["const"]);
    assert_eq!(decoded.folders.len(), fs::read_dir(&root).unwrap().count());
    for (folder, wire) in decoded
        .folders
        .iter()
        .zip(json["folders"].as_array().unwrap())
    {
        assert_fields(&schema["$defs"]["folder"], wire);
        assert_fields(&schema["$defs"]["identity"], &wire["identity"]);
        assert_fields(&schema["$defs"]["checks"], &wire["checks"]);
        assert!(folder.identity.is_some(), "{}", folder.path);
        assert!(!folder.reasons.is_empty(), "{}", folder.path);
        assert_eq!(folder.root, "fixture");
        assert!(folder.bytes.is_none());
        assert!(folder.bytes_reason.is_some());
    }
    let expired = decoded
        .folders
        .iter()
        .find(|f| f.kind.as_deref() == Some("tmp"))
        .unwrap();
    assert_eq!(expired.verdict, Verdict::Keep);
    assert_eq!(expired.checks[&CheckName::InUse], CheckStatus::CouldNotRun);
    assert_eq!(expired.checks[&CheckName::NeverTouch], CheckStatus::Failed);
    let unleased = decoded.folders.iter().find(|f| f.kind.is_none()).unwrap();
    assert_eq!(unleased.verdict, Verdict::ReportOnly);

    let mut revision = decoded.config_revision;
    for name in [PORTABLE, LOCAL] {
        let file = config_dir.join(name);
        let body = fs::read_to_string(&file).unwrap();
        fs::write(&file, format!("{body}\n# changed {name}\n")).unwrap();
        let current = store.plan(None, None).unwrap().config_revision;
        assert_ne!(current, revision, "{name}");
        revision = current;
    }
}

fn assert_fields(shape: &Value, instance: &Value) {
    for required in shape["required"].as_array().unwrap() {
        assert!(
            instance.get(required.as_str().unwrap()).is_some(),
            "{required}"
        );
    }
    for field in instance.as_object().unwrap().keys() {
        assert!(shape["properties"].get(field).is_some(), "{field}");
    }
}

fn tree_digest(root: &Path) -> blake3::Hash {
    fn hash_tree(root: &Path, path: &Path, hash: &mut blake3::Hasher) {
        let mut entries: Vec<_> = fs::read_dir(path)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        entries.sort();
        for path in entries {
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .unwrap()
                .as_bytes();
            hash.update(&(name.len() as u64).to_le_bytes());
            hash.update(name);
            if path.is_dir() {
                hash.update(b"d");
                hash_tree(root, &path, hash);
            } else {
                hash.update(b"f");
                hash.update(blake3::hash(&fs::read(path).unwrap()).as_bytes());
            }
        }
    }
    let mut hash = blake3::Hasher::new();
    hash_tree(root, root, &mut hash);
    hash.finalize()
}

#[test]
fn never_touch_loads_from_both_scopes_and_dry_run_leaves_both_files_alone() {
    let dir = tempfile::tempdir().unwrap();
    let portable = "version = 1\n[policy]\nnever_touch = ['shared*', 'BOTH']\n";
    let local = "version = 1\n[policy]\nnever_touch = ['machine?', 'both']\n";
    fs::write(dir.path().join(PORTABLE), portable).unwrap();
    fs::write(dir.path().join(LOCAL), local).unwrap();
    let store = ManagedStore::at(dir.path());
    assert_eq!(
        store.config().unwrap().effective.never_touch,
        ["shared*", "BOTH", "machine?"]
    );
    assert!(settings()
        .iter()
        .any(|setting| setting.id == "policy.never_touch"));

    let before = tree_digest(dir.path());
    let add = store
        .edit_never_touch(
            NeverTouchEdit::Add {
                pattern: "new*".into(),
                local: true,
            },
            true,
        )
        .unwrap();
    assert!(add.dry_run);
    assert_eq!(add.files[0].file, LOCAL);
    assert_eq!(
        add.files[0].after["policy"]["never_touch"],
        json!(["machine?", "both", "new*"])
    );
    let remove = store
        .edit_never_touch(
            NeverTouchEdit::Remove {
                pattern: "SHARED*".into(),
                local: false,
            },
            true,
        )
        .unwrap();
    assert!(remove.dry_run);
    assert_eq!(remove.files[0].file, PORTABLE);
    assert_eq!(
        remove.files[0].after["policy"]["never_touch"],
        json!(["BOTH"])
    );
    assert_eq!(tree_digest(dir.path()), before);
}

#[test]
fn invalid_never_touch_patterns_point_to_their_file_and_say_how_to_fix_them() {
    let dir = tempfile::tempdir().unwrap();
    let store = ManagedStore::at(dir.path());
    for name in [PORTABLE, LOCAL] {
        let path = dir.path().join(name);
        for pattern in ["", "  ", "path/sub", r"path\sub"] {
            fs::write(
                &path,
                format!("version = 1\n[policy]\nnever_touch = ['{pattern}']\n"),
            )
            .unwrap();
            let error = store.config().unwrap_err().to_string();
            assert!(
                error.contains(name) && error.contains("policy.never_touch"),
                "{error}"
            );
            assert!(
                error.contains("Fix:") && error.contains("folder name"),
                "{error}"
            );
        }
        fs::remove_file(path).unwrap();
    }
}

#[test]
fn a_plan_is_never_saved_inside_a_managed_folder() {
    let fixture = tempfile::tempdir().unwrap();
    let config_dir = fixture.path().join("config");
    let root = fixture.path().join("managed");
    let folder = root.join("work");
    fs::create_dir_all(&folder).unwrap();
    let store = ManagedStore::at(&config_dir);
    store
        .edit_config(
            ManagedConfigEdit::AddRoot {
                id: "fixture".into(),
                mode: ManagedRootMode::Observe,
                path: Some(root.display().to_string()),
            },
            false,
        )
        .unwrap();

    let before = tree_digest(&root);
    for output in [
        folder.join("plan.json"),
        folder.join("nested").join("plan.json"),
    ] {
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let before = tree_digest(&root);
        let error = store.plan(None, Some(&output)).unwrap_err().to_string();
        assert!(error.contains("outside managed folders"), "{error}");
        assert!(!output.exists());
        assert_eq!(tree_digest(&root), before);
    }
    fs::remove_dir(folder.join("nested")).unwrap();
    assert_eq!(tree_digest(&root), before);

    for output in [root.join("plan.json"), fixture.path().join("plan.json")] {
        store.plan(None, Some(&output)).unwrap();
        assert!(output.is_file(), "{}", output.display());
        fs::remove_file(output).unwrap();
    }
}
