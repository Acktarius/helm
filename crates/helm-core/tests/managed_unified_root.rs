#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::fs;
use std::path::Path;
use std::sync::Arc;

use helm_api::{
    ManagedConfigEdit, ManagedFolderCommand, ManagedLeaseState, ManagedReportQuery,
    ManagedRootMode, ManagedVerdict, Query, QueryResult,
};
use helm_core::managed::{ActionResult, ManagedStore};
use helm_core::{build_registry, default_keymap, handle_query, Workspace};
use helm_testkit::FakeVfs;
use helm_vfs::{MountTable, VPath, VfsProvider};
use serde_json::json;

fn write_toml(dir: &Path, portable: &str, local: &str) {
    fs::write(dir.join("managed.toml"), portable).expect("write managed.toml");
    fs::write(dir.join("managed.local.toml"), local).expect("write managed.local.toml");
}

fn canonical_display(path: &Path) -> String {
    #[cfg(windows)]
    let p = dunce::canonicalize(path).expect("canonicalize");
    #[cfg(not(windows))]
    let p = fs::canonicalize(path).expect("canonicalize");
    p.display().to_string()
}

#[test]
fn t1_1_unified_root_config_and_auto_prune_schema() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg_dir = tmp.path().join("cfg");
    let unified_root = tmp.path().join("unified");
    let legacy_root = tmp.path().join("legacy");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::create_dir_all(&unified_root).unwrap();
    fs::create_dir_all(&legacy_root).unwrap();

    let portable = r#"
version = 1

[sessions]
root = "main"
caches = "main"
scratch = "main"
auto_env = true

[[root]]
id = "main"
mode = "allocate"
kinds = ["all"]
layout = "by-kind"
auto_quarantine = true
auto_purge = false

[[root]]
id = "legacy"
mode = "observe"
kind = "tmp"

[[kind]]
id = "tmp"
retain_days = 2
auto_quarantine = true
auto_purge = false
"#;
    let local = format!(
        "version = 1\n[paths]\nmain = {}\nlegacy = {}\n",
        toml::Value::String(unified_root.display().to_string()),
        toml::Value::String(legacy_root.display().to_string()),
    );
    write_toml(&cfg_dir, portable, &local);

    let store = ManagedStore::at(&cfg_dir);
    let view = store.config().expect("unified v1 config should validate");
    let encoded = serde_json::to_value(&view.effective).expect("serialize effective config");
    assert_eq!(encoded["sessions"]["autoEnv"], json!(true));

    let roots = encoded["roots"].as_array().expect("roots array");
    let main = roots.iter().find(|r| r["id"] == "main").expect("main root");
    assert_eq!(main["layout"], json!("by-kind"));
    assert_eq!(main["kinds"], json!(["all"]));
    assert_eq!(main["autoQuarantine"], json!(true));
    assert_eq!(main["autoPurge"], json!(false));

    let legacy = roots
        .iter()
        .find(|r| r["id"] == "legacy")
        .expect("legacy root");
    assert_eq!(legacy["layout"], json!("flat"));
    assert_eq!(legacy["kind"], json!("tmp"));

    // Editable via ManagedConfigEdit::Set
    store
        .edit_config(
            ManagedConfigEdit::Set {
                setting: "sessions.auto_env".into(),
                value: "false".into(),
            },
            false,
        )
        .expect("set sessions.auto_env");
    store
        .edit_config(
            ManagedConfigEdit::Set {
                setting: "kind.scratch.auto_quarantine".into(),
                value: "true".into(),
            },
            false,
        )
        .expect("set kind.scratch.auto_quarantine");
    let updated = serde_json::to_value(&store.config().unwrap().effective).unwrap();
    assert_eq!(updated["sessions"]["autoEnv"], json!(false));

    // Cache cannot opt into auto_quarantine
    let cache_err = store.edit_config(
        ManagedConfigEdit::Set {
            setting: "kind.cache.auto_quarantine".into(),
            value: "true".into(),
        },
        true,
    );
    assert!(
        cache_err.is_err(),
        "cache has no age-based expiry and must refuse auto_quarantine"
    );
}

#[test]
fn t1_2_by_kind_root_inventory_allocation_and_plan() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg_dir = tmp.path().join("cfg");
    let unified = tmp.path().join("unified");
    let subset = tmp.path().join("subset");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::create_dir_all(&unified).unwrap();
    fs::create_dir_all(&subset).unwrap();

    let portable = r#"
version = 1

[policy]
never_touch = ["keep-me-*"]

[[root]]
id = "unified"
mode = "allocate"
kinds = ["all"]
layout = "by-kind"

[[root]]
id = "subset"
mode = "allocate"
kinds = ["tmp", "cache"]
layout = "by-kind"
"#;
    let local = format!(
        "version = 1\n[paths]\nunified = {}\nsubset = {}\n",
        toml::Value::String(unified.display().to_string()),
        toml::Value::String(subset.display().to_string()),
    );
    write_toml(&cfg_dir, portable, &local);
    let store = ManagedStore::at(&cfg_dir);

    // Allocate a tmp folder inside unified -> placed in <unified>/tmp/<folder>
    let created = store
        .command(
            ManagedFolderCommand::New {
                kind: "tmp".into(),
                why: "build temp".into(),
                root: Some("unified".into()),
                name: Some("build-temp".into()),
            },
            false,
        )
        .expect("allocate tmp in unified by-kind root");
    let ActionResult::Folder(folder) = created else {
        panic!("expected folder result");
    };
    let created_path = std::path::PathBuf::from(&folder.path);
    assert_eq!(
        created_path.parent().and_then(|p| p.file_name()),
        Some(std::ffi::OsStr::new("tmp")),
        "expected folder under tmp/ bucket, got {}",
        folder.path
    );
    assert_eq!(folder.state, ManagedLeaseState::Bound);

    // Subset root accepts tmp, refuses evidence
    let refused = store.command(
        ManagedFolderCommand::New {
            kind: "evidence".into(),
            why: "test screenshots".into(),
            root: Some("subset".into()),
            name: None,
        },
        false,
    );
    assert!(
        refused.is_err(),
        "subset root with kinds=[tmp, cache] must refuse allocating evidence"
    );

    // Create an expired bound tmp folder and a never_touch expired tmp folder inside unified/tmp
    let expired_dir = unified.join("tmp").join("old-tmp");
    let protected_dir = unified.join("tmp").join("keep-me-tmp");
    fs::create_dir_all(&expired_dir).unwrap();
    fs::create_dir_all(&protected_dir).unwrap();
    fs::write(expired_dir.join("a.txt"), b"hello").unwrap();
    fs::write(protected_dir.join("b.txt"), b"keep").unwrap();

    for dir in [&expired_dir, &protected_dir] {
        let canon = canonical_display(dir);
        let lease = json!({
            "schema": "helm.lease/v1",
            "kind": "tmp",
            "producer": "test",
            "created": "2020-01-01T00:00:00Z",
            "retainUntil": "2020-01-02T00:00:00Z",
            "path": canon,
        });
        fs::write(
            dir.join(".helm-lease.json"),
            serde_json::to_vec(&lease).unwrap(),
        )
        .unwrap();
    }

    // Report discovers folders inside per-kind buckets
    let report = store
        .report(ManagedReportQuery {
            root: Some("unified".into()),
        })
        .expect("report unified root");
    assert_eq!(report.roots.len(), 1);
    let paths: Vec<_> = report.roots[0]
        .folders
        .iter()
        .map(|f| f.path.as_str())
        .collect();
    assert!(
        paths.iter().any(|p| p.ends_with("old-tmp")),
        "expected old-tmp in report, got {paths:?}"
    );
    assert!(
        paths.iter().any(|p| p.ends_with("keep-me-tmp")),
        "expected keep-me-tmp in report, got {paths:?}"
    );

    // Pin/unpin works on by-kind child folders
    store
        .command(
            ManagedFolderCommand::Pin {
                path: expired_dir.display().to_string(),
            },
            false,
        )
        .expect("pin by-kind child");
    let pinned_plan = store.plan(Some("unified"), None).expect("plan pinned");
    let pinned_row = pinned_plan
        .folders
        .iter()
        .find(|f| f.path.ends_with("old-tmp"))
        .expect("old-tmp in plan");
    assert_eq!(
        pinned_row.verdict,
        ManagedVerdict::Keep,
        "pinned folder in by-kind root must be kept"
    );

    store
        .command(
            ManagedFolderCommand::Unpin {
                path: expired_dir.display().to_string(),
            },
            false,
        )
        .expect("unpin by-kind child");
    let plan = store.plan(Some("unified"), None).expect("plan unpinned");
    let expired_row = plan
        .folders
        .iter()
        .find(|f| f.path.ends_with("old-tmp"))
        .expect("old-tmp in plan");
    assert_eq!(
        expired_row.verdict,
        ManagedVerdict::Quarantine,
        "expired unpinned folder in by-kind root should be eligible for Quarantine, reasons: {:?}",
        expired_row.reasons
    );
    let protected_row = plan
        .folders
        .iter()
        .find(|f| f.path.ends_with("keep-me-tmp"))
        .expect("keep-me-tmp in plan");
    assert_eq!(
        protected_row.verdict,
        ManagedVerdict::Keep,
        "never_touch folder in by-kind root must be kept"
    );
}

#[test]
fn t1_3_settings_view_and_describe_cover_unified_root_and_auto_prune() {
    let descriptions = helm_core::managed::settings();
    let ids: Vec<&str> = descriptions.iter().map(|d| d.id).collect();
    for required in [
        "sessions.auto_env",
        "root.<id>.kinds",
        "root.<id>.layout",
        "root.<id>.auto_quarantine",
        "root.<id>.auto_purge",
        "kind.auto_quarantine",
        "kind.auto_purge",
    ] {
        assert!(
            ids.contains(&required),
            "missing description {required:?} in {ids:?}"
        );
    }

    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg_dir = tmp.path().join("cfg");
    let root_dir = tmp.path().join("managed");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::create_dir_all(&root_dir).unwrap();

    let vfs = Arc::new(FakeVfs::builder().dir("/").build());
    let mut mounts = MountTable::new();
    mounts.mount(
        VPath::root(),
        Arc::clone(&vfs) as Arc<dyn VfsProvider + Send + Sync>,
    );
    let mut workspace = Workspace::new(mounts, VPath::root(), VPath::root()).expect("workspace");
    workspace.set_managed_store(ManagedStore::at(&cfg_dir));

    let edit: ManagedConfigEdit = serde_json::from_value(json!({
        "action": "add-location",
        "draft": {
            "id": "main",
            "mode": "allocate",
            "path": root_dir.display().to_string(),
            "kinds": ["all"],
            "layout": "by-kind",
            "autoQuarantine": true
        }
    }))
    .expect("deserialize unified ManagedLocationDraft");

    let dry = ManagedStore::at(&cfg_dir)
        .edit_config(edit.clone(), true)
        .expect("dry-run add unified location");
    assert!(dry.dry_run);
    assert!(!cfg_dir.join("managed.toml").exists());

    ManagedStore::at(&cfg_dir)
        .edit_config(edit, false)
        .expect("save unified location");

    let registry = build_registry().expect("registry");
    let keymap = default_keymap().expect("keymap");
    let QueryResult::ManagedSettings(snapshot) = handle_query(
        Some(&mut workspace),
        &registry,
        &keymap,
        Query::ManagedSettings,
    )
    .expect("query managed settings") else {
        panic!("expected ManagedSettings");
    };

    let keys: Vec<&str> = snapshot.values.iter().map(|v| v.key.as_str()).collect();
    for expected in [
        "sessions.auto_env",
        "root.main.kinds",
        "root.main.layout",
        "root.main.auto_quarantine",
        "root.main.auto_purge",
        "kind.tmp.auto_quarantine",
        "kind.tmp.auto_purge",
    ] {
        assert!(
            keys.contains(&expected),
            "missing setting value {expected:?} in {keys:?}"
        );
    }
    let desc_ids: Vec<&str> = snapshot
        .descriptions
        .iter()
        .map(|d| d.id.as_str())
        .collect();
    assert!(desc_ids.contains(&"sessions.auto_env"));
    assert!(desc_ids.contains(&"root.<id>.kinds"));
    assert!(desc_ids.contains(&"kind.auto_quarantine"));
}

#[test]
fn t1_4_unified_defaults_and_auto_prune_precedence() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg_dir = tmp.path().join("cfg");
    let unified = tmp.path().join("unified");
    let custom = tmp.path().join("custom");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::create_dir_all(&unified).unwrap();
    fs::create_dir_all(&custom).unwrap();

    let store = ManagedStore::at(&cfg_dir);
    // Creating a unified allocate root auto-defaults unset sessions.root/caches/scratch
    let add_unified: ManagedConfigEdit = serde_json::from_value(json!({
        "action": "add-location",
        "draft": {
            "id": "main",
            "mode": "allocate",
            "path": unified.display().to_string(),
            "kinds": ["all"]
        }
    }))
    .expect("parse add unified draft");
    store.edit_config(add_unified, false).expect("add unified");

    let config = store.config().expect("load config").effective;
    assert_eq!(config.sessions.root.as_deref(), Some("main"));
    assert_eq!(config.sessions.caches.as_deref(), Some("main"));
    assert_eq!(config.sessions.scratch.as_deref(), Some("main"));

    // Default auto-prune is off for everything
    let main_root = config.roots.iter().find(|r| r.id == "main").unwrap();
    assert!(!config.auto_prune(Some(main_root), "tmp").auto_quarantine);
    assert!(!config.auto_prune(Some(main_root), "tmp").auto_purge);

    // Enabling kind.tmp.auto_quarantine enables it for main_root (which has no override)
    store
        .edit_config(
            ManagedConfigEdit::Set {
                setting: "kind.tmp.auto_quarantine".into(),
                value: "true".into(),
            },
            false,
        )
        .unwrap();
    let config = store.config().unwrap().effective;
    let main_root = config.roots.iter().find(|r| r.id == "main").unwrap();
    assert!(config.auto_prune(Some(main_root), "tmp").auto_quarantine);
    assert!(
        !config
            .auto_prune(Some(main_root), "scratch")
            .auto_quarantine
    );
    assert!(!config.auto_prune(Some(main_root), "cache").auto_quarantine);

    // Root override beats kind default: explicitly disable auto_quarantine on main
    store
        .edit_config(
            ManagedConfigEdit::Set {
                setting: "root.main.auto_quarantine".into(),
                value: "false".into(),
            },
            false,
        )
        .unwrap();
    let config = store.config().unwrap().effective;
    let main_root = config.roots.iter().find(|r| r.id == "main").unwrap();
    assert!(!config.auto_prune(Some(main_root), "tmp").auto_quarantine);

    // Legacy single-kind flat root keeps working identically
    store
        .edit_config(
            ManagedConfigEdit::AddRoot {
                id: "legacy".into(),
                mode: ManagedRootMode::Observe,
                path: Some(custom.display().to_string()),
            },
            false,
        )
        .unwrap();
    let config = store.config().unwrap().effective;
    let legacy = config.roots.iter().find(|r| r.id == "legacy").unwrap();
    assert_eq!(legacy.layout, helm_api::ManagedRootLayout::Flat);
}

#[test]
fn narrowing_kinds_preserves_persisted_by_kind_layout() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg_dir = tmp.path().join("cfg");
    let unified = tmp.path().join("unified");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::create_dir_all(&unified).unwrap();

    let store = ManagedStore::at(&cfg_dir);
    let add_unified: ManagedConfigEdit = serde_json::from_value(json!({
        "action": "add-location",
        "draft": {
            "id": "main",
            "mode": "allocate",
            "path": unified.display().to_string(),
            "kinds": ["all"]
        }
    }))
    .unwrap();
    store.edit_config(add_unified, false).unwrap();

    // Allocate a folder inside main/tmp/
    let created = store
        .command(
            ManagedFolderCommand::New {
                kind: "tmp".into(),
                why: "stays visible".into(),
                root: Some("main".into()),
                name: Some("stays-visible".into()),
            },
            false,
        )
        .unwrap();
    let ActionResult::Folder(folder) = created else {
        panic!("expected folder");
    };

    // Unset sessions.caches/scratch first so narrowing kinds to ["tmp"] is valid
    store
        .edit_config(
            ManagedConfigEdit::Set {
                setting: "sessions.caches".into(),
                value: "unset".into(),
            },
            false,
        )
        .unwrap();
    store
        .edit_config(
            ManagedConfigEdit::Set {
                setting: "sessions.scratch".into(),
                value: "unset".into(),
            },
            false,
        )
        .unwrap();
    store
        .edit_config(
            ManagedConfigEdit::Set {
                setting: "root.main.kinds".into(),
                value: r#"["tmp"]"#.into(),
            },
            false,
        )
        .unwrap();

    let config = store.config().unwrap().effective;
    assert_eq!(config.roots[0].layout, helm_api::ManagedRootLayout::ByKind);
    let report = store
        .report(ManagedReportQuery {
            root: Some("main".into()),
        })
        .unwrap();
    assert!(
        report.roots[0]
            .folders
            .iter()
            .any(|row| row.path == folder.path),
        "existing folder in tmp/ must stay visible after narrowing kinds"
    );
}

#[test]
fn session_location_rejects_root_that_forbids_its_kind() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg_dir = tmp.path().join("cfg");
    let subset = tmp.path().join("subset");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::create_dir_all(&subset).unwrap();

    let store = ManagedStore::at(&cfg_dir);
    let add_subset: ManagedConfigEdit = serde_json::from_value(json!({
        "action": "add-location",
        "draft": {
            "id": "subset",
            "mode": "allocate",
            "path": subset.display().to_string(),
            "kinds": ["tmp", "cache"]
        }
    }))
    .unwrap();
    store.edit_config(add_subset, false).unwrap();

    let err = store
        .edit_config(
            ManagedConfigEdit::Set {
                setting: "sessions.scratch".into(),
                value: "subset".into(),
            },
            false,
        )
        .expect_err("sessions.scratch must refuse a root limited to tmp and cache");
    assert!(
        err.to_string().contains("scratch"),
        "expected scratch mismatch error, got: {err}"
    );
}

#[test]
fn t2_1_auto_configure_tools_wires_sessions_and_all_bundled_profiles() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg_dir = tmp.path().join("cfg");
    let unified = tmp.path().join("unified");
    let repo = tmp.path().join("rust-repo");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::create_dir_all(&unified).unwrap();
    fs::create_dir_all(&repo).unwrap();
    fs::write(repo.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();

    let store = ManagedStore::at(&cfg_dir);
    let edit: ManagedConfigEdit = serde_json::from_value(json!({
        "action": "add-location",
        "draft": {
            "id": "main",
            "mode": "allocate",
            "path": unified.display().to_string(),
            "kinds": ["all"],
            "autoConfigureTools": true
        }
    }))
    .expect("deserialize draft with autoConfigureTools");
    store
        .edit_config(edit, false)
        .expect("add unified root with auto_configure_tools");

    let config = store.config().unwrap().effective;
    assert_eq!(config.sessions.root.as_deref(), Some("main"));
    assert_eq!(config.sessions.caches.as_deref(), Some("main"));
    assert_eq!(config.sessions.scratch.as_deref(), Some("main"));
    assert!(config.sessions.auto_env, "auto_env should default true");

    for bundled in [
        "cargo",
        "sccache",
        "go",
        "gradle",
        "npm",
        "pnpm",
        "pip",
        "uv",
        "jest",
        "vitest",
        "playwright",
    ] {
        assert!(
            config.profiles.iter().any(|p| p == bundled),
            "expected bundled profile {bundled:?} in {:?}",
            config.profiles
        );
    }

    let env_result = store
        .command(
            ManagedFolderCommand::Env {
                shell: helm_api::ManagedSessionShell::Json,
                repo: Some(repo.display().to_string()),
                producer: Some("test-2-1".into()),
                pid: None,
            },
            false,
        )
        .expect("managed env immediately after auto-configure");
    let ActionResult::Session { output, .. } = env_result else {
        panic!("expected Session result");
    };
    let cargo_target = output
        .env
        .get("CARGO_TARGET_DIR")
        .expect("CARGO_TARGET_DIR emitted");
    assert!(
        cargo_target.contains("cache"),
        "expected CARGO_TARGET_DIR inside cache bucket, got {cargo_target}"
    );
    assert!(output.env.contains_key("TMP"));
    assert!(output.env.contains_key("TEMP"));
    assert!(output.env.contains_key("TMPDIR"));
    assert!(output.path.contains("tmp"));
}

#[test]
fn t2_2_helm_terminal_and_command_dock_inject_auto_env_and_close_session() {
    use helm_api::CmdlineSubmitOutcome;
    use helm_platform::shell::{
        FakeShellRun, FakeShellRunner, OutputChunk, OutputStream, ShellRunner,
    };
    use helm_platform::terminal::{FakeTerminal, TerminalLauncher};
    use helm_vfs::LocalProvider;
    use std::time::{Duration, Instant};

    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg_dir = tmp.path().join("cfg");
    let unified = tmp.path().join("unified");
    let repo = tmp.path().join("my-rust-app");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::create_dir_all(&unified).unwrap();
    fs::create_dir_all(&repo).unwrap();
    fs::write(repo.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();

    let store = ManagedStore::at(&cfg_dir);
    let edit: ManagedConfigEdit = serde_json::from_value(json!({
        "action": "add-location",
        "draft": {
            "id": "main",
            "mode": "allocate",
            "path": unified.display().to_string(),
            "kinds": ["all"],
            "autoConfigureTools": true
        }
    }))
    .expect("draft");
    store.edit_config(edit, false).unwrap();

    let provider = Arc::new(LocalProvider::new(tmp.path().to_path_buf()));
    let mut mounts = MountTable::new();
    mounts.mount(
        VPath::root(),
        Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>,
    );
    let repo_vp = VPath::parse("/my-rust-app").unwrap();
    let mut workspace = Workspace::new(mounts, repo_vp.clone(), repo_vp).expect("workspace");
    workspace.set_managed_store(store.clone());

    let fake_terminal = Arc::new(FakeTerminal::new());
    workspace.set_terminal_launcher(Arc::clone(&fake_terminal) as Arc<dyn TerminalLauncher>);
    let fake_shell = Arc::new(FakeShellRunner::new([FakeShellRun::Output {
        chunks: vec![OutputChunk {
            stream: OutputStream::Stdout,
            bytes: b"ok\n".to_vec(),
        }],
        exit_code: 0,
    }]));
    workspace.set_shell_runner(Arc::clone(&fake_shell) as Arc<dyn ShellRunner>);

    // 1. shell.open_terminal injects managed session env
    workspace.open_terminal().expect("open_terminal");
    let term_envs = fake_terminal.launched_envs();
    assert_eq!(term_envs.len(), 1, "expected 1 terminal launch with env");
    let term_env = &term_envs[0];
    assert!(
        term_env.contains_key("CARGO_TARGET_DIR"),
        "expected CARGO_TARGET_DIR in terminal env: {term_env:?}"
    );
    let session_dir = term_env
        .get("HELM_SESSION_DIR")
        .expect("HELM_SESSION_DIR in terminal env");
    assert!(
        std::path::Path::new(session_dir)
            .join(".helm-lease.json")
            .is_file(),
        "terminal session lease must exist on disk"
    );

    // 2. Command Dock injects managed session env and closes session on exit
    let (outcome, rx) = workspace
        .submit_cmdline_with_output(helm_core::PaneSide::Left, "cargo --version".into(), true)
        .expect("submit cmdline");
    assert!(matches!(outcome, CmdlineSubmitOutcome::RunStarted { .. }));
    while rx.recv_timeout(Duration::from_secs(5)).is_ok() {}

    // Poll until the session lease has `ended` recorded on disk
    let shell_envs = fake_shell.request_envs();
    assert_eq!(shell_envs.len(), 1, "expected 1 command dock run with env");
    let cmd_env = &shell_envs[0];
    assert!(
        cmd_env.contains_key("CARGO_TARGET_DIR"),
        "expected CARGO_TARGET_DIR in command dock env: {cmd_env:?}"
    );
    let cmd_session_dir = cmd_env
        .get("HELM_SESSION_DIR")
        .expect("HELM_SESSION_DIR in command dock env");
    let lease_file = std::path::Path::new(cmd_session_dir).join(".helm-lease.json");
    let deadline = Instant::now() + Duration::from_secs(5);
    let ended = loop {
        let raw = fs::read_to_string(&lease_file).unwrap_or_default();
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&raw) {
            if parsed.get("ended").and_then(|v| v.as_str()).is_some() {
                break true;
            }
        }
        if Instant::now() >= deadline {
            break false;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(
        ended,
        "Command Dock must record session close (`ended`) on exit in {}",
        lease_file.display()
    );
}

#[test]
fn auto_env_error_is_surfaced_instead_of_silently_launching() {
    use helm_platform::shell::{FakeShellRun, FakeShellRunner, ShellRunner};
    use helm_platform::terminal::{FakeTerminal, TerminalLauncher};
    use helm_vfs::LocalProvider;

    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg_dir = tmp.path().join("cfg");
    let unified = tmp.path().join("unified");
    let repo = tmp.path().join("repo");
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::create_dir_all(&unified).unwrap();
    fs::create_dir_all(&repo).unwrap();

    // Corrupt managed.toml while explicit managed store is configured
    fs::write(cfg_dir.join("managed.toml"), "version = 99\n").unwrap();

    let provider = Arc::new(LocalProvider::new(tmp.path().to_path_buf()));
    let mut mounts = MountTable::new();
    mounts.mount(
        VPath::root(),
        Arc::clone(&provider) as Arc<dyn VfsProvider + Send + Sync>,
    );
    let repo_vp = VPath::parse("/repo").unwrap();
    let mut workspace = Workspace::new(mounts, repo_vp.clone(), repo_vp).expect("workspace");
    workspace.set_managed_store(ManagedStore::at(&cfg_dir));

    let fake_terminal = Arc::new(FakeTerminal::new());
    workspace.set_terminal_launcher(Arc::clone(&fake_terminal) as Arc<dyn TerminalLauncher>);
    let fake_shell = Arc::new(FakeShellRunner::new([FakeShellRun::Output {
        chunks: Vec::new(),
        exit_code: 0,
    }]));
    workspace.set_shell_runner(Arc::clone(&fake_shell) as Arc<dyn ShellRunner>);

    assert!(
        workspace.open_terminal().is_err(),
        "open_terminal must surface managed config/session errors"
    );
    assert!(
        fake_terminal.launched().is_empty(),
        "terminal must not spawn when auto-env fails"
    );
    assert!(
        workspace
            .submit_cmdline_with_output(helm_core::PaneSide::Left, "echo hi".into(), true)
            .is_err(),
        "Command Dock must surface managed config/session errors"
    );
    assert!(
        fake_shell.requests().is_empty(),
        "shell must not spawn when auto-env fails"
    );
}

#[test]
fn t2_4_shell_hook_install_idempotent_remove_byte_exact_and_dry_run() {
    use helm_api::{ManagedShellHookAction, ManagedShellHookShell};

    let tmp = tempfile::tempdir().expect("tempdir");
    let cfg_dir = tmp.path().join("cfg");
    fs::create_dir_all(&cfg_dir).unwrap();
    let store = ManagedStore::at(&cfg_dir);

    for (shell, original) in [
        (
            ManagedShellHookShell::Pwsh,
            b"# my profile\r\nSet-PSReadLineOption -EditMode Vi\r\n".as_slice(),
        ),
        (
            ManagedShellHookShell::Bash,
            b"export EDITOR=nvim\n".as_slice(),
        ),
        (
            ManagedShellHookShell::Zsh,
            b"setopt HIST_IGNORE_DUPS".as_slice(),
        ),
        (ManagedShellHookShell::Fish, b"".as_slice()),
    ] {
        let profile = tmp.path().join(format!("profile-{shell:?}.rc"));
        fs::write(&profile, original).unwrap();

        // Dry-run install writes nothing and prints snippet
        let dry = store
            .shell_hook(shell, ManagedShellHookAction::Install, Some(&profile), true)
            .expect("dry-run install");
        assert!(dry.dry_run);
        assert!(dry.snippet.contains("# >>> helm managed folders >>>"));
        assert!(dry.snippet.contains("# <<< helm managed folders <<<"));
        assert_eq!(fs::read(&profile).unwrap(), original);
        assert!(
            dry.advisory_only_tools.iter().any(|t| t.id == "jest"),
            "advisory_only_tools should list jest: {:?}",
            dry.advisory_only_tools
        );
        assert!(
            dry.advisory_only_tools.iter().any(|t| t.id == "vitest"),
            "advisory_only_tools should list vitest: {:?}",
            dry.advisory_only_tools
        );

        // Install once
        let first = store
            .shell_hook(
                shell,
                ManagedShellHookAction::Install,
                Some(&profile),
                false,
            )
            .expect("install");
        assert!(first.installed);
        assert!(first.changed);
        let after_first = fs::read(&profile).unwrap();

        // Install twice is idempotent
        let second = store
            .shell_hook(
                shell,
                ManagedShellHookAction::Install,
                Some(&profile),
                false,
            )
            .expect("re-install");
        assert!(second.installed);
        assert!(!second.changed);
        assert_eq!(fs::read(&profile).unwrap(), after_first);

        // Remove leaves original byte-identical
        let removed = store
            .shell_hook(shell, ManagedShellHookAction::Remove, Some(&profile), false)
            .expect("remove");
        assert!(!removed.installed);
        assert!(removed.changed);
        assert_eq!(
            fs::read(&profile).unwrap(),
            original,
            "profile must be byte-identical after install+remove for {shell:?}"
        );
    }
}
