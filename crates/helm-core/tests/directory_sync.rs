use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use helm_api::{Command, Query, QueryResult};
use helm_core::{build_registry, default_keymap, handle_command, handle_query, Workspace};
use helm_testkit::FakeVfs;
use helm_vfs::{MountTable, VPath};
use serde_json::{json, Value};

#[allow(clippy::unwrap_used)] // Shared test helper.
fn workspace(fixture: FakeVfs) -> Workspace {
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), Arc::new(fixture));
    Workspace::new(
        mounts,
        VPath::parse("/left").unwrap(),
        VPath::parse("/right").unwrap(),
    )
    .unwrap()
}

#[allow(clippy::unwrap_used)] // Shared test helper.
fn execute(ws: &mut Workspace, id: &str, args: Value) -> Result<(), helm_api::ApiError> {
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
fn compare(ws: &mut Workspace, options: Value) -> Value {
    execute(ws, "sync.start", options).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let registry = build_registry().unwrap();
    let keymap = default_keymap().unwrap();
    loop {
        let query: Query =
            serde_json::from_value(json!({"SyncWindow":{"offset":0,"len":256}})).unwrap();
        let answer: QueryResult = handle_query(Some(&mut *ws), &registry, &keymap, query).unwrap();
        let answer = serde_json::to_value(answer).unwrap();
        let answer = &answer["SyncWindow"];
        if answer["status"] != "scanning" {
            assert!(answer["rows"].is_array(), "{answer}");
            return answer.clone();
        }
        assert!(Instant::now() < deadline, "sync scan did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn recursive_scan_distinguishes_metadata_from_bytes_and_applies_filter() {
    let mut ws = workspace(
        FakeVfs::builder()
            .dir("/left")
            .dir("/right")
            .dir("/left/nested")
            .dir("/right/nested")
            .file_with_content("/left/nested/same.txt", "abc")
            .file_with_content("/right/nested/same.txt", "xyz")
            .file_with_content("/left/nested/other.bin", "one")
            .file_with_content("/left/conflict.txt", "file")
            .dir("/right/conflict.txt")
            .build(),
    );
    for (by_content, expected) in [(false, "equal_metadata"), (true, "content_differs")] {
        let answer = compare(
            &mut ws,
            json!({"by_content": by_content, "filter": "*.txt", "ignore_date": true}),
        );
        assert_eq!(answer["status"], "ready");
        let rows = answer["rows"].as_array().unwrap();
        let classification = |path| {
            rows.iter()
                .find(|row| row["relative_path"] == path)
                .map(|row| row["classification"].as_str().unwrap())
        };
        assert_eq!(classification("nested/same.txt"), Some(expected));
        assert_eq!(classification("conflict.txt"), Some("type_conflict"));
        assert_eq!(classification("nested/other.bin"), None);
    }
}
