#![allow(clippy::unwrap_used, reason = "Test fixture setup must succeed")]

use std::sync::Arc;

use helm_api::{ApiErrorKind, Command, JobState, PaneSide, Query, QueryResult};
use helm_core::{
    build_registry, default_keymap, handle_command, handle_query, SettingsStore, Workspace,
};
use helm_testkit::FakeVfs;
use helm_vfs::{MountTable, VPath, VfsProvider};
use serde_json::{json, Value};

fn parse(text: &str, match_case: bool) -> Result<QueryResult, helm_api::ApiError> {
    handle_query(
        None,
        &build_registry().unwrap(),
        &default_keymap().unwrap(),
        Query::ParseTransferFilter {
            text: text.into(),
            match_case,
        },
    )
}

#[test]
fn parses_quoted_patterns_and_folder_markers_without_a_workspace() {
    let result = parse(
        r#"*.rs;"My Notes*.md" | *.bak "build output"/ target\ "a|b""#,
        true,
    )
    .unwrap();
    let QueryResult::TransferFilter(filter) = result else {
        panic!("expected parsed filter");
    };
    assert_eq!(filter.include, ["*.rs", "My Notes*.md"]);
    assert_eq!(filter.exclude_files, ["*.bak", "a|b"]);
    assert_eq!(filter.exclude_folders, ["build output", "target"]);
    assert!(filter.match_case);
}

#[test]
fn rejects_syntax_and_names_the_offending_pattern() {
    for (input, item) in [("*.rs | a | b", "|"), ("\"unfinished", "unfinished")] {
        let error = parse(input, false).unwrap_err();
        assert_eq!(error.kind, ApiErrorKind::InvalidArguments);
        assert!(error.reason.contains(item), "{error:?}");
    }

    let too_many = vec!["*"; helm_api::FIND_MAX_EXCLUDE_PATTERNS + 1].join(" ");
    let too_long = "x".repeat(helm_api::FIND_EXCLUDE_PATTERN_MAX_BYTES + 1);
    for (input, field, index) in [
        (too_many, "include", helm_api::FIND_MAX_EXCLUDE_PATTERNS),
        (too_long, "include", 0),
        ("| a/b/".into(), "exclude_folders", 0),
        ("\"\"".into(), "include", 0),
    ] {
        let error = parse(&input, false).unwrap_err();
        assert_eq!(
            error.kind,
            ApiErrorKind::InvalidTransferPattern {
                field: field.into(),
                index
            }
        );
    }
}

fn command(workspace: &mut Workspace, command: Value) -> Option<QueryResult> {
    handle_command(
        workspace,
        &build_registry().unwrap(),
        serde_json::from_value::<Command>(command).unwrap(),
    )
    .unwrap()
}

fn wait_for_selection(workspace: &Workspace) {
    while !workspace
        .column(PaneSide::Left)
        .active()
        .file()
        .unwrap()
        .session()
        .is_complete()
    {
        std::thread::yield_now();
    }
}

#[test]
fn confirmation_reuses_a_destination_preview_and_submits_its_own_options() {
    let root = tempfile::tempdir().unwrap();
    let store = SettingsStore::at(root.path().join("settings.toml"));
    std::fs::write(store.path(), "version = 1\n[transfer]\nverify = true\n").unwrap();
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/src")
            .dir("/out")
            .file_with_content("/src/keep.rs", b"keep")
            .file_with_content("/src/skip.log", b"skip")
            .build(),
    );
    let source = VPath::parse("/src").unwrap();
    let destination = VPath::parse("/out").unwrap();
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), vfs.clone());
    let mut workspace =
        Workspace::new_with_settings(mounts, source, destination, Some(store)).unwrap();
    wait_for_selection(&workspace);
    workspace.select_all().unwrap();
    let engine = Arc::new(helm_ops::Engine::new(
        vfs.clone(),
        workspace.job_event_sink(),
    ));
    workspace.attach_engine(engine.clone());

    let draft = workspace
        .prepare_transfer(helm_api::TransferOperation::Copy)
        .unwrap();
    let preview = workspace
        .prepare_transfer_validation(draft.capture, "/out".into())
        .perform();
    assert!(workspace
        .finish_transfer_validation(preview)
        .refusal
        .is_none());
    let speed = helm_ops::MIN_TRANSFER_SPEED_LIMIT * 4;
    let Some(QueryResult::TransferConfirmation(result)) = command(
        &mut workspace,
        json!({"ConfirmTransfer": {
            "capture": draft.capture, "destination": "/out", "interpretation": "Directory",
            "options": {"filter": {"include": ["*.rs"]}, "verify": false, "speed_limit": speed},
        }}),
    ) else {
        panic!("expected a confirmation");
    };
    let id = result.job.unwrap();
    assert_eq!(engine.wait(id), Some(JobState::Completed));
    let options = engine.job(id).unwrap().transfer_options;
    assert!(!options.verify);
    assert_eq!(options.speed_limit, Some(speed));
    assert_eq!(options.filter.unwrap().include, ["*.rs"]);
    assert!(vfs.metadata(&VPath::parse("/out/keep.rs").unwrap()).is_ok());
    assert!(vfs
        .metadata(&VPath::parse("/out/skip.log").unwrap())
        .is_err());

    let Some(QueryResult::JobQueued(id)) = command(
        &mut workspace,
        json!({"SubmitJob": {"submission": {"CopyTo": {
            "source": "/src/skip.log", "target": "/out/default.log",
        }}, "conflict": "Fail"}}),
    ) else {
        panic!("expected an exact-target copy");
    };
    assert_eq!(engine.wait(id), Some(JobState::Completed));
    let job = engine.job(id).unwrap();
    assert!(job.transfer_options.verify);
    assert_eq!(job.verified_files, ["/src/skip.log"].len() as u64);
}

#[test]
fn internal_drop_and_native_import_use_the_saved_verify_default() {
    let root = tempfile::tempdir().unwrap();
    let store = SettingsStore::at(root.path().join("settings.toml"));
    std::fs::write(store.path(), "version = 1\n[transfer]\nverify = true\n").unwrap();
    let src = root.path().join("src");
    let out = root.path().join("out");
    let import = root.path().join("import.txt");
    std::fs::create_dir(&src).unwrap();
    std::fs::create_dir(&out).unwrap();
    std::fs::write(src.join("drop.txt"), b"pane drop").unwrap();
    std::fs::write(&import, b"clipboard or OS drop").unwrap();
    let destination = VPath::from_os_path(&out).unwrap();
    let mut workspace = Workspace::new_with_settings(
        MountTable::platform_local(),
        VPath::from_os_path(&src).unwrap(),
        destination.clone(),
        Some(store),
    )
    .unwrap();
    wait_for_selection(&workspace);
    workspace.select_all().unwrap();
    let engine = Arc::new(helm_ops::Engine::new(
        workspace.vfs_provider(),
        workspace.job_event_sink(),
    ));
    workspace.attach_engine(engine.clone());

    let captured_destination = json!({
        "pane": "right",
        "tab": workspace.column(PaneSide::Right).active().id(),
        "path": destination.to_string(),
    });
    command(
        &mut workspace,
        json!({"Execute": {
            "id": "file.copy", "args": {"destination": captured_destination},
        }}),
    );
    let drop = engine.jobs()[0].id;
    let Some(QueryResult::JobQueued(paste)) = command(
        &mut workspace,
        json!({"ImportFiles": {
            "destination": captured_destination, "sources": [import], "intent": "Copy",
            "conflict": "Fail",
        }}),
    ) else {
        panic!("expected an import job");
    };
    for (job, name, contents) in [
        (drop, "drop.txt", b"pane drop".as_slice()),
        (paste, "import.txt", b"clipboard or OS drop".as_slice()),
    ] {
        assert_eq!(engine.wait(job), Some(JobState::Completed));
        assert!(engine.job(job).unwrap().transfer_options.verify);
        assert_eq!(engine.job(job).unwrap().verified_files, [name].len() as u64);
        assert_eq!(std::fs::read(out.join(name)).unwrap(), contents);
    }
}
