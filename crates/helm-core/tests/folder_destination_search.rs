//! Full-collection cached ranking and typed folder identities.
#![allow(clippy::expect_used)]
use helm_api::{FavoriteGroup, FavoriteRecord, PaneSide};
use helm_core::{favorite_local_target, FavoriteStore, Workspace};
use helm_testkit::{FakeVfs, FaultRule, OpKind};
use helm_vfs::{MountTable, VPath};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn record(n: usize, name: &str, path: &str) -> FavoriteRecord {
    FavoriteRecord {
        id: format!("f{n}"),
        name: name.into(),
        target: favorite_local_target(&VPath::parse(path).expect("path")),
        group_id: None,
        alias: None,
        quick_key: None,
    }
}

fn fixture(
    records: Vec<FavoriteRecord>,
    groups: Vec<FavoriteGroup>,
) -> (tempfile::TempDir, Workspace, Arc<FakeVfs>, FavoriteStore) {
    #[derive(serde::Serialize)]
    struct Document {
        version: u32,
        revision: u64,
        favorite: Vec<FavoriteRecord>,
        group: Vec<FavoriteGroup>,
    }
    let dir = tempfile::tempdir().expect("directory");
    let store = FavoriteStore::at(dir.path().join("hotlist.toml"));
    std::fs::write(
        store.path(),
        toml::to_string(&Document {
            version: 2,
            revision: 1,
            favorite: records,
            group: groups,
        })
        .expect("document"),
    )
    .expect("seed");
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/active")
            .dir("/other")
            .build()
            .with_kind(helm_vfs::ProviderKind::Local),
    );
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), vfs.clone());
    let mut workspace = Workspace::new(
        mounts,
        VPath::parse("/active").expect("path"),
        VPath::parse("/other").expect("path"),
    )
    .expect("workspace");
    for side in [PaneSide::Left, PaneSide::Right] {
        let session = workspace
            .column(side)
            .active()
            .file()
            .expect("file")
            .session();
        let until = Instant::now() + Duration::from_secs(5);
        while !session.is_complete() && Instant::now() < until {
            std::thread::yield_now();
        }
        assert!(session.is_complete());
    }
    workspace
        .attach_hotlist_store(store.clone())
        .expect("attach");
    for op in [OpKind::List, OpKind::Metadata, OpKind::Read] {
        vfs.schedule(FaultRule::delay(op, Duration::ZERO));
    }
    (dir, workspace, vfs, store)
}

fn args(text: &str, generation: u64) -> Value {
    json!({"mode":"destination","source":"favorites","len":20,"text":text,"generation":generation})
}

fn search(workspace: &mut Workspace, args: Value) -> Result<Value, helm_api::ApiError> {
    let query = serde_json::from_value(json!({"FolderSearch":{"query":args}}))
        .expect("destination mode is accepted by the real query decoder");
    let result = helm_core::handle_query(
        Some(workspace),
        &helm_core::build_registry().expect("registry"),
        &helm_core::default_keymap().expect("keymap"),
        query,
    )?;
    Ok(serde_json::to_value(result).expect("wire result")["FolderSearch"].clone())
}

#[test]
fn destination_runtime_searches_all_groups_without_io_and_echoes_generation() {
    let mut records: Vec<_> = (0..1000)
        .map(|n| record(n, "src", &format!("/client-{n}/src")))
        .collect();
    let expected = records.last().expect("last fixture").id.clone();
    records.last_mut().expect("last").group_id = Some("clients".into());
    let (_dir, mut ws, vfs, store) = fixture(
        records,
        vec![FavoriteGroup {
            id: "clients".into(),
            name: "Customers".into(),
        }],
    );
    let before = ws.session_snapshot();
    let bytes = std::fs::read(store.path()).expect("store");
    std::fs::write(store.path(), "broken TOML [").expect("prove cache only");
    let page = search(&mut ws, args("customers client-999 src", 37)).expect("search");
    assert_eq!(page["total"], 1);
    assert_eq!(page["rows"][0]["favorite_id"], expected);
    assert_eq!(
        page["rows"][0]["destination"]["availability"]["kind"],
        "available"
    );
    assert_eq!(
        page["rows"][0]["destination"]["editable_text"],
        format!("/client-999/src{}", std::path::MAIN_SEPARATOR)
    );
    assert_eq!(page["generation"], 37);
    assert_eq!(page["mode"], "destination");
    assert_eq!(page["path_input"], false);
    let next_generation =
        search(&mut ws, args("customers client-999 src", 38)).expect("new generation");
    assert_eq!(next_generation["generation"], 38);
    assert_eq!(next_generation["revision"], page["revision"]);
    assert_eq!(ws.session_snapshot(), before);
    assert!(vfs
        .fault_reports()
        .iter()
        .all(|report| report.calls_seen == 0));
    assert_eq!(ws.connection_attempts().retained_count(), 0);
    assert_eq!(
        std::fs::read(store.path()).expect("unchanged"),
        b"broken TOML ["
    );
    assert!(!bytes.is_empty());
}

#[test]
fn destination_direct_ranking_never_falls_back_and_empty_or_paths_are_not_suggestions() {
    let mut exact = record(0, "Different", "/exact");
    exact.alias = Some("Src".into());
    let (_dir, mut ws, _, _) = fixture(
        vec![
            record(2, "source", "/fuzzy"),
            record(1, "src-extra", "/prefix"),
            exact,
        ],
        vec![],
    );
    let page = search(&mut ws, args("sRc", 1)).expect("rank");
    assert_eq!(
        page["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|row| row["id"].as_str().expect("id"))
            .collect::<Vec<_>>(),
        ["f0", "f1"]
    );
    for text in ["sue", "", "  "] {
        let page = search(&mut ws, args(text, 2)).expect("no suggestions");
        assert_eq!(page["total"], 0);
        assert_eq!(page["path_input"], false);
    }
    for text in [
        "/srv/data",
        "~/notes",
        "sftp://host/data",
        "smb://host/share",
        "C:\\Data",
        "../folder",
    ] {
        let page = search(&mut ws, args(text, 3)).expect("path");
        assert_eq!(page["total"], 0);
        assert_eq!(page["path_input"], true, "{text}");
    }
    assert_eq!(
        search(&mut ws, args("Different", 4)).expect("plain label")["total"],
        1
    );
}

#[test]
fn destination_limits_paging_conflicts_and_workspace_errors_are_typed() {
    let records: Vec<_> = (0..45)
        .map(|n| record(n, "same", &format!("/case-{n}")))
        .collect();
    let expected_total = records.len();
    let expected_next_id = records[20].id.clone();
    let (_dir, mut ws, _, _) = fixture(records, vec![]);
    let first = search(&mut ws, args("same", 1)).expect("first");
    assert_eq!(first["rows"].as_array().expect("rows").len(), 20);
    assert_eq!(first["total"], expected_total);
    assert_eq!(first["more"], true);
    let mut next = args("same", 2);
    next["offset"] = json!(20);
    next["expected_revision"] = first["revision"].clone();
    assert_eq!(
        search(&mut ws, next).expect("next")["rows"][0]["id"],
        expected_next_id
    );
    let mut invalid = args("same", 3);
    invalid["len"] = json!(u32::MAX);
    assert!(
        matches!(search(&mut ws,invalid).expect_err("window limit").kind,helm_api::ApiErrorKind::FavoriteLimit{field,max:20} if field=="window")
    );
    let mut invalid = args("same", 3);
    invalid["source"] = json!("all");
    assert!(
        matches!(search(&mut ws,invalid).expect_err("source").kind,helm_api::ApiErrorKind::FavoriteValidation{field,..} if field=="source")
    );
    assert!(
        matches!(search(&mut ws,args(&"\u{e9}".repeat(513),3)).expect_err("query limit").kind,helm_api::ApiErrorKind::FavoriteLimit{field,max:1024} if field=="query")
    );
    let mut stale = args("changed", 4);
    stale["expected_revision"] = first["revision"].clone();
    assert_eq!(
        search(&mut ws, stale).expect_err("conflict").kind,
        helm_api::ApiErrorKind::FavoriteConflict
    );
    let query =
        serde_json::from_value(json!({"FolderSearch":{"query":args("same",5)}})).expect("query");
    assert_eq!(
        helm_core::handle_query(
            None,
            &helm_core::build_registry().expect("registry"),
            &helm_core::default_keymap().expect("keymap"),
            query
        )
        .expect_err("workspace")
        .kind,
        helm_api::ApiErrorKind::NoWorkspace
    );
}

#[test]
fn destination_rows_preserve_repair_and_lossless_text_unavailability() {
    let mut legacy = record(0, "repair", "/unused");
    legacy.target = helm_api::FavoriteTarget::UnresolvedLegacy {
        path: "old".into(),
        reason: "Choose a folder".into(),
    };
    let mut forgotten = record(1, "repair", "/unused");
    forgotten.target = helm_api::FavoriteTarget::SavedConnection {
        connection_id: "forgotten".into(),
        relative_path: "deep".into(),
    };
    let controls = record(2, "repair", "/bad\nname");
    let (_dir, mut ws, _, _) = fixture(vec![legacy, forgotten, controls], vec![]);
    let page = search(&mut ws, args("repair", 1)).expect("availability");
    let rows = page["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 3);
    for row in &rows[..2] {
        assert_eq!(row["destination"]["availability"]["kind"], "needs_repair");
        assert!(row["destination"]["editable_text"].is_null());
    }
    assert_eq!(
        rows[2]["destination"]["availability"]["kind"],
        "not_representable"
    );
    assert!(rows[2]["destination"]["editable_text"].is_null());
}
