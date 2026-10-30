//! favorite-places task 1.3: the frozen command contract for place actions.
//!
//! `hotlist.open_group` and `hotlist.undo_open` are registered with typed
//! argument schemas and no default chord in either shipped composition. Until
//! tasks 3.2 and 3.5 wire them, executing either fails closed with the typed
//! not-wired error and changes nothing; it never answers a stale favorite
//! mutation result.
#![allow(clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use helm_api::{ApiErrorKind, Command, PaneSide};
use helm_core::{
    build_registry, default_keymap, default_keymap_with_terminal, handle_command, Category, NoArgs,
    Workspace,
};
use helm_testkit::FakeVfs;
use helm_vfs::{MountTable, ProviderKind, VPath};
use serde_json::{json, Value};

/// The frozen IDs and the argument type each one registers.
fn place_commands() -> [(&'static str, schemars::schema::RootSchema); 2] {
    [
        (
            "hotlist.open_group",
            schemars::schema_for!(helm_api::HotlistOpenGroupArgs),
        ),
        ("hotlist.undo_open", schemars::schema_for!(NoArgs)),
    ]
}

#[test]
fn place_commands_are_registered_with_typed_schemas_and_no_default_chord() {
    let registry = build_registry().expect("registry");
    for (id, schema) in place_commands() {
        let meta = registry
            .enumerate()
            .into_iter()
            .find(|meta| meta.id.as_str() == id)
            .unwrap_or_else(|| panic!("{id} is not registered"));
        assert_eq!(meta.category, Category::Hotlist, "{id}");
        assert_eq!(meta.default_binding, None, "{id} reserves no chord");
        assert_eq!(
            meta.binding_args_schema, None,
            "{id} accepts no binding args"
        );
        assert_eq!(
            meta.args_schema, schema,
            "{id} registers its frozen argument type"
        );
    }
    for (name, keymap) in [
        ("desktop", default_keymap().expect("desktop keymap")),
        (
            "terminal",
            default_keymap_with_terminal().expect("terminal keymap"),
        ),
    ] {
        for (id, _) in place_commands() {
            assert!(
                keymap.bindings().all(|(_, binding)| binding.command != id),
                "{name} composition binds {id}"
            );
        }
    }
}

#[test]
fn unwired_place_commands_fail_closed_and_change_nothing() {
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/left")
            .dir("/right")
            .file("/left/a.txt", 1)
            .build()
            .with_kind(ProviderKind::Local),
    );
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), vfs);
    let mut ws = Workspace::new(
        mounts,
        VPath::parse("/left").expect("path"),
        VPath::parse("/right").expect("path"),
    )
    .expect("workspace");
    let registry = build_registry().expect("registry");
    let tabs =
        |ws: &Workspace| [PaneSide::Left, PaneSide::Right].map(|side| ws.column(side).tabs().len());
    let before = tabs(&ws);

    for (id, args) in [
        (
            "hotlist.open_group",
            json!({"group_id": "group-work", "accept_truncation": true}),
        ),
        ("hotlist.undo_open", Value::Null),
    ] {
        let command: Command =
            serde_json::from_value(json!({"Execute": {"id": id, "args": args}})).expect("wire");
        let error = handle_command(&mut ws, &registry, command)
            .expect_err("an unwired place command must not report success");
        assert_eq!(error.kind, ApiErrorKind::CommandNotWired, "{id}: {error:?}");
        assert_eq!(error.target.as_deref(), Some(id));
    }
    assert_eq!(tabs(&ws), before, "no tab was created or closed");
}

/// The frozen argument schema is checked before the fail-closed answer, so a
/// caller learns about a misspelled argument rather than "not wired".
#[test]
fn open_group_arguments_are_validated_against_the_frozen_schema() {
    let registry = build_registry().expect("registry");
    registry
        .validate_args(
            "hotlist.open_group",
            &json!({"group_id": "g", "accept_truncation": false}),
        )
        .expect("frozen names are accepted");
    let error = registry
        .validate_args(
            "hotlist.open_group",
            &json!({"group_id": "g", "accept_truncate": true}),
        )
        .expect_err("unknown field");
    assert!(
        matches!(error, helm_core::CoreError::InvalidArguments { .. }),
        "{error:?}"
    );
    registry
        .validate_args("hotlist.undo_open", &Value::Null)
        .expect("Undo open takes no arguments");
}

/// A workspace whose store holds one folder favorite at `/fav`.
fn workspace_with_folder_favorite() -> (
    Workspace,
    helm_core::FavoriteStore,
    String,
    tempfile::TempDir,
) {
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/left")
            .dir("/right")
            .dir("/fav")
            .build()
            .with_kind(ProviderKind::Local),
    );
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), vfs);
    let dir = tempfile::tempdir().expect("tempdir");
    let store = helm_core::FavoriteStore::at(dir.path().join("hotlist.toml"));
    let (_, result) = store
        .mutate(
            None,
            helm_api::FavoriteMutation::Add {
                record: helm_api::FavoriteRecord::folder(
                    "",
                    "Fav",
                    helm_core::favorite_local_target(&VPath::parse("/fav").expect("path")),
                ),
            },
        )
        .expect("seed");
    let mut ws = Workspace::new(
        mounts,
        VPath::parse("/left").expect("path"),
        VPath::parse("/right").expect("path"),
    )
    .expect("workspace");
    ws.attach_hotlist_store(store.clone()).expect("attach");
    (ws, store, result.record_id.expect("id"), dir)
}

fn execute(ws: &mut Workspace, id: &str, args: Value) -> Result<(), helm_api::ApiError> {
    let command: Command =
        serde_json::from_value(json!({"Execute": {"id": id, "args": args}})).expect("wire");
    handle_command(ws, &build_registry().expect("registry"), command).map(|_| ())
}

fn assert_field_error(result: Result<(), helm_api::ApiError>, field: &str) {
    let error = result.expect_err("refused");
    assert_eq!(
        error.kind,
        ApiErrorKind::FavoriteValidation {
            field: field.into()
        },
        "{error:?}"
    );
}

/// Pair-only arguments on a single-folder favorite are a typed argument error
/// naming the argument, and nothing opens.
#[test]
fn pair_arguments_on_a_folder_favorite_are_refused_by_name() {
    let (mut ws, _store, id, _dir) = workspace_with_folder_favorite();
    let before = ws.column(PaneSide::Left).active().id();
    for (field, args) in [
        ("pair_mode", json!({"id": id, "pair_mode": "new_tabs"})),
        ("swap", json!({"id": id, "swap": true})),
        ("side", json!({"id": id, "side": "left"})),
    ] {
        assert_field_error(execute(&mut ws, "hotlist.go", args), field);
    }
    assert_field_error(
        execute(
            &mut ws,
            "folders.resolve",
            json!({"favorite_id": id, "side": "right"}),
        ),
        "side",
    );
    assert_field_error(
        execute(
            &mut ws,
            "folders.resolve",
            json!({"path": "/fav", "side": "right"}),
        ),
        "side",
    );
    assert_eq!(ws.column(PaneSide::Left).active().id(), before);
    assert_eq!(ws.column(PaneSide::Left).tabs().len(), 1);
}

/// Pairs and presets parse under their frozen names but this build's v2 store
/// refuses them with a typed field error and leaves the file untouched.
#[test]
fn pair_and_preset_writes_fail_closed_until_the_v3_store() {
    let (mut ws, store, id, _dir) = workspace_with_folder_favorite();
    let before = std::fs::read(store.path()).expect("file");
    let target = serde_json::to_value(helm_core::favorite_local_target(
        &VPath::parse("/fav").expect("path"),
    ))
    .expect("target");
    let revision = store.load().expect("load").revision();

    let both_panes = ws.capture_folder_context(None);
    assert_field_error(
        execute(&mut ws, "hotlist.add", json!({"both_panes": both_panes})),
        "both_panes",
    );
    assert_field_error(
        execute(
            &mut ws,
            "hotlist.add",
            json!({"record": {"id": "", "name": "P", "kind": "pair", "left": target, "right": target}}),
        ),
        "kind",
    );
    let mut with_view = target.clone();
    with_view["view"] = json!({"landing": "newest-file"});
    assert_field_error(
        execute(
            &mut ws,
            "hotlist.edit",
            json!({"expected_revision": revision, "mutation": {"kind": "edit", "record": {"id": id, "name": "Fav", "target": with_view}}}),
        ),
        "view",
    );
    assert_eq!(std::fs::read(store.path()).expect("file"), before);
}

/// Adding a preset to an already saved folder target must not slip through the
/// duplicate-target reveal: unsupported place content is refused before the
/// store looks for an existing record. A plain duplicate is still revealed.
#[test]
fn duplicate_target_add_with_a_preset_is_refused_before_the_reveal() {
    let (mut ws, store, id, _dir) = workspace_with_folder_favorite();
    let before = std::fs::read(store.path()).expect("file");
    let live = |ws: &Workspace| ws.hotlist_window(0, 0, None).expect("window").revision;
    let revision = live(&ws);
    let mut target = serde_json::to_value(helm_core::favorite_local_target(
        &VPath::parse("/fav").expect("path"),
    ))
    .expect("target");
    let plain = target.clone();
    for view in [json!({"filter": "a\nb"}), json!({"hidden": "show"})] {
        target["view"] = view;
        assert_field_error(
            execute(
                &mut ws,
                "hotlist.add",
                json!({"record": {"id": "", "name": "Fav again", "target": target}}),
            ),
            "view",
        );
        assert_eq!(live(&ws), revision, "live collection unchanged");
        assert_eq!(std::fs::read(store.path()).expect("file"), before);
    }

    let command: Command = serde_json::from_value(json!({"Execute": {
        "id": "hotlist.add",
        "args": {"record": {"id": "", "name": "Fav again", "target": plain}},
    }}))
    .expect("wire");
    match handle_command(&mut ws, &build_registry().expect("registry"), command) {
        Ok(Some(helm_api::QueryResult::FavoriteMutation(result))) => {
            assert_eq!(result.record_id.as_deref(), Some(id.as_str()));
            assert!(
                !result.changed,
                "a plain duplicate reveals the saved record"
            );
        }
        other => panic!("expected the existing record, got {other:?}"),
    }
    assert_eq!(std::fs::read(store.path()).expect("file"), before);
}
