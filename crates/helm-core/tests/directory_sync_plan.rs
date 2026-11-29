use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use helm_api::{ApiError, Command, Query};
use helm_core::{build_registry, default_keymap, handle_command, handle_query, Workspace};
use helm_testkit::{FakeVfs, Fault, FaultRule, OpKind};
use helm_vfs::{MountTable, VPath, VfsError, VfsProvider, WriteOptions};
use serde_json::{json, Value};

#[allow(clippy::unwrap_used)] // Shared test helper.
fn path(value: &str) -> VPath {
    VPath::parse(value).unwrap()
}

#[allow(clippy::unwrap_used)] // Shared test helper.
fn workspace(fixture: Arc<FakeVfs>) -> Workspace {
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), fixture);
    Workspace::new(mounts, path("/left"), path("/right")).unwrap()
}

#[allow(clippy::unwrap_used)] // Shared test helper.
fn execute(ws: &mut Workspace, id: &str, args: Value) -> Result<(), ApiError> {
    handle_command(
        ws,
        &build_registry().unwrap(),
        Command::Execute {
            id: id.into(),
            args,
            binding_chord: None,
        },
    )
    .map(|_| ())
}

#[allow(clippy::unwrap_used)] // Shared test helper.
fn window(ws: &mut Workspace, finished: impl Fn(&Value) -> bool) -> Value {
    let deadline = Instant::now() + Duration::from_secs(8);
    let registry = build_registry().unwrap();
    let keymap = default_keymap().unwrap();
    loop {
        let query: Query =
            serde_json::from_value(json!({"SyncWindow":{"offset":0,"len":256}})).unwrap();
        let answer = handle_query(Some(&mut *ws), &registry, &keymap, query).unwrap();
        let answer = &serde_json::to_value(answer).unwrap()["SyncWindow"];
        if finished(answer) {
            return answer.clone();
        }
        assert!(Instant::now() < deadline, "sync did not finish: {answer}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[allow(clippy::unwrap_used)] // Shared test helper.
fn compare(ws: &mut Workspace, options: Value) -> Value {
    execute(ws, "sync.start", options).unwrap();
    window(ws, |answer| answer["status"] != "scanning")
}

#[allow(clippy::unwrap_used)] // Shared test helper.
fn preview(ws: &mut Workspace) -> Value {
    execute(ws, "sync.preview", Value::Null).unwrap();
    let answer = window(ws, |answer| answer["plan_status"] != "preparing");
    assert_eq!(answer["plan_status"], "previewed", "{answer}");
    answer["preview"].clone()
}

#[test]
fn plan_receipt_changes_after_a_direction_override_and_rejects_old_approval() {
    let bytes = b"left fixture";
    let mut ws = workspace(Arc::new(
        FakeVfs::builder()
            .dir("/left")
            .dir("/right")
            .file_with_content("/left/new.txt", bytes.to_vec())
            .build(),
    ));
    let _ = compare(&mut ws, json!({}));
    let first = preview(&mut ws);
    assert_eq!(first["copy_count"], 1);
    assert_eq!(first["known_bytes"], bytes.len());
    execute(
        &mut ws,
        "sync.set_action",
        json!({"relative_path":"new.txt","action":"skip"}),
    )
    .unwrap();
    let second = preview(&mut ws);
    assert_eq!(second["copy_count"], 0);
    assert_ne!(first["plan_digest"], second["plan_digest"]);
    let error = execute(
        &mut ws,
        "sync.apply",
        json!({"plan_digest":first["plan_digest"]}),
    )
    .unwrap_err();
    assert!(error.reason.contains("digest"), "{error:?}");
}

#[test]
fn plan_refuses_deletes_when_a_source_subtree_could_not_be_read() {
    let keeper = path("/right/only.txt");
    let mut fixture = FakeVfs::builder()
        .dir("/left")
        .dir("/right")
        .dir("/left/sealed")
        .dir("/right/sealed")
        .file("/right/sealed/hidden.txt", 2)
        .file("/right/only.txt", 4)
        .build();
    fixture.inject(
        &path("/left/sealed"),
        Fault::Error(VfsError::Io {
            message: "Permission denied".into(),
        }),
    );
    let fixture = Arc::new(fixture);
    let mut ws = workspace(fixture.clone());
    let answer = compare(&mut ws, json!({"asymmetric":true}));
    assert_eq!(answer["status"], "ready");
    assert!(answer["rows"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["relative_path"] == "sealed" && row["classification"] == "unreadable"));
    let preview = preview(&mut ws);
    assert_eq!(preview["delete_count"], 0);
    assert_eq!(preview["deletions_blocked"], true);
    let error = execute(
        &mut ws,
        "sync.apply",
        json!({"plan_digest":preview["plan_digest"]}),
    )
    .unwrap_err();
    assert!(error.reason.contains("delet"), "{error:?}");
    assert_eq!(fixture.metadata(&keeper).unwrap().size, 4);
    assert_eq!(
        fixture
            .metadata(&path("/right/sealed/hidden.txt"))
            .unwrap()
            .size,
        2
    );
}

#[test]
fn explainable_scan_limit_blocks_deletion_and_bounds_windows() {
    let mut builder = FakeVfs::builder().dir("/left").dir("/right");
    for i in 0..300 {
        builder = builder.file(&format!("/right/file-{i:03}"), 1);
    }
    let mut ws = workspace(Arc::new(builder.build()));
    let answer = compare(&mut ws, json!({"asymmetric":true,"entry_limit":280}));
    assert_eq!(answer["status"], "truncated");
    assert_eq!(answer["observed_entries"], json!([0, 280]));
    assert_eq!(answer["total_rows"], 280);
    assert_eq!(answer["rows"].as_array().unwrap().len(), 256);
    let preview = preview(&mut ws);
    assert_eq!(preview["delete_count"], 0);
    assert_eq!(preview["deletions_blocked"], true);
}

#[test]
fn cancellation_is_visible_while_a_provider_is_blocked_and_cannot_authorize_deletes() {
    let blocked = path("/left/blocked");
    let fixture = FakeVfs::builder()
        .dir("/left")
        .dir("/right")
        .dir("/left/blocked")
        .file("/right/keeper.txt", 5)
        .build();
    let (fault, gate) = FaultRule::hang(OpKind::List);
    fixture.schedule(fault.on_path(&blocked));
    let fixture = Arc::new(fixture);
    let mut ws = workspace(fixture.clone());
    execute(&mut ws, "sync.start", json!({"asymmetric":true})).unwrap();
    let entered = gate.wait_until_entered(Duration::from_secs(5));
    let result = execute(&mut ws, "sync.cancel", Value::Null);
    let observed = window(&mut ws, |_| true);
    gate.release();
    assert!(entered, "recursive list did not reach the fault");
    result.unwrap();
    assert_eq!(observed["status"], "cancelled");
    let preview = preview(&mut ws);
    assert_eq!(preview["deletions_blocked"], true);
    assert_eq!(preview["delete_count"], 0);
    assert_eq!(
        fixture.metadata(&path("/right/keeper.txt")).unwrap().size,
        5
    );
}

#[test]
fn apply_revalidates_the_filesystem_before_queueing_even_with_unknown_mtime() {
    let source = path("/left/send.txt");
    let target = path("/right/send.txt");
    let fixture = Arc::new(
        FakeVfs::builder()
            .dir("/left")
            .dir("/right")
            .file_with_content("/left/send.txt", b"before".to_vec())
            .build(),
    );
    let mut ws = workspace(fixture.clone());
    let engine = Arc::new(helm_ops::Engine::new(
        ws.mounted_provider().as_provider(),
        |_| {},
    ));
    ws.attach_engine(engine.clone());
    let _ = compare(&mut ws, json!({}));
    let approved = preview(&mut ws);
    let mut write = fixture.write(&source, WriteOptions::default()).unwrap();
    write.write_all(b"edited").unwrap();
    write.finish().unwrap();
    execute(
        &mut ws,
        "sync.apply",
        json!({"plan_digest":approved["plan_digest"]}),
    )
    .unwrap();
    let answer = window(&mut ws, |answer| answer["plan_status"] != "applying");
    assert_eq!(answer["plan_status"], "failed");
    assert!(answer["plan_error"].as_str().unwrap().contains("digest"));
    assert!(engine.jobs().is_empty());
    assert!(matches!(
        fixture.metadata(&target),
        Err(VfsError::NotFound { .. })
    ));
}
