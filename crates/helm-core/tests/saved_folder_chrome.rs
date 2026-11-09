//! Saved annotations follow durable typed identity and cached store publication.
#![allow(clippy::expect_used)]
use helm_api::{FavoriteGroup, FavoriteRecord, PaneSide};
use helm_core::{favorite_local_target, FavoriteStore, Workspace};
use helm_testkit::{FakeVfs, FaultRule, OpKind};
use helm_vfs::{MountTable, ProviderKind, VPath};
use std::sync::Arc;

fn path(value: &str) -> VPath {
    VPath::parse(value).expect("path")
}
fn record(id: &str, name: &str, value: &str) -> FavoriteRecord {
    FavoriteRecord {
        id: id.into(),
        name: name.into(),
        place: helm_api::FavoritePlace::Folder(favorite_local_target(&path(value)).into()),
        group_id: Some("team".into()),
        alias: None,
        quick_key: None,
    }
}
fn write_store(store: &FavoriteStore, revision: u64, records: Vec<FavoriteRecord>) {
    #[derive(serde::Serialize)]
    struct Document {
        version: u32,
        revision: u64,
        favorite: Vec<FavoriteRecord>,
        group: Vec<FavoriteGroup>,
    }
    let document = Document {
        version: 2,
        revision,
        favorite: records,
        group: vec![FavoriteGroup {
            id: "team".into(),
            name: "Projects".into(),
        }],
    };
    std::fs::write(store.path(), toml::to_string(&document).expect("document")).expect("write");
}
fn fixture(
    kind: ProviderKind,
    records: Vec<FavoriteRecord>,
) -> (tempfile::TempDir, Workspace, FavoriteStore, Arc<FakeVfs>) {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = FavoriteStore::at(dir.path().join("favorites.toml"));
    write_store(&store, 1, records);
    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/Case")
            .dir("/case")
            .build()
            .with_kind(kind),
    );
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), vfs.clone());
    let mut workspace = Workspace::new(mounts, path("/Case"), path("/case")).expect("workspace");
    for side in [PaneSide::Left, PaneSide::Right] {
        let session = workspace
            .column(side)
            .active()
            .file()
            .expect("file")
            .session();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !session.is_complete() && std::time::Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(session.is_complete());
    }
    workspace
        .attach_hotlist_store(store.clone())
        .expect("attach");
    for op in [OpKind::List, OpKind::Metadata, OpKind::Read] {
        vfs.schedule(FaultRule::delay(op, std::time::Duration::ZERO));
    }
    (dir, workspace, store, vfs)
}
fn annotation(workspace: &mut Workspace, side: PaneSide) -> serde_json::Value {
    let tab = workspace.column(side).active().id();
    let result = helm_core::handle_query(
        Some(workspace),
        &helm_core::build_registry().expect("registry"),
        &helm_core::default_keymap().expect("keymap"),
        helm_api::Query::PaneChrome { tab },
    )
    .expect("query");
    serde_json::to_value(result).expect("json")["PaneChrome"]["saved_folder"].clone()
}

#[test]
fn saved_chrome_global_first_and_bounded_duplicate_names_use_exact_cached_targets() {
    let mut records: Vec<_> = (0..6)
        .map(|n| record(&format!("f{n}"), &format!("Label {n}"), "/Case"))
        .collect();
    records[1].group_id = None; // F2's grouped winner differs from global saved order.
    let further_names: Vec<_> = records
        .iter()
        .skip(1)
        .take(3)
        .map(|record| record.name.clone())
        .collect();
    let expected = serde_json::json!({"kind":"saved","id":records[0].id,"name":records[0].name,"group":"Projects",
        "other_names":further_names,"other_count":records.len()-1});
    records.push(record("lower", "Different case", "/case"));
    let (_dir, mut workspace, store, vfs) = fixture(ProviderKind::Local, records);
    let bytes = b"broken TOML [";
    std::fs::write(store.path(), bytes).expect("unobserved external change");
    for _ in 0..20 {
        assert_eq!(annotation(&mut workspace, PaneSide::Left), expected);
    }
    assert_eq!(annotation(&mut workspace, PaneSide::Right)["id"], "lower");
    assert!(vfs
        .fault_reports()
        .iter()
        .all(|report| report.calls_seen == 0));
    assert_eq!(std::fs::read(store.path()).expect("bytes"), bytes);
}

#[test]
fn saved_chrome_refresh_failure_and_recovery_replace_the_annotation() {
    let (_dir, mut workspace, store, _) =
        fixture(ProviderKind::Local, vec![record("first", "First", "/Case")]);
    assert_eq!(annotation(&mut workspace, PaneSide::Left)["id"], "first");
    write_store(&store, 2, vec![record("new", "Changed", "/Case")]);
    assert_eq!(annotation(&mut workspace, PaneSide::Left)["id"], "first");
    workspace
        .hotlist_refresh()
        .expect("publish external refresh");
    assert_eq!(annotation(&mut workspace, PaneSide::Left)["id"], "new");
    std::fs::write(store.path(), "broken TOML [").expect("corrupt");
    assert!(workspace.hotlist_refresh().is_err());
    assert_eq!(
        annotation(&mut workspace, PaneSide::Left)["kind"],
        "unavailable"
    );
    write_store(&store, 3, vec![]);
    workspace.hotlist_refresh().expect("recover");
    assert!(annotation(&mut workspace, PaneSide::Left).is_null());
}

#[test]
fn saved_chrome_virtual_routes_never_claim_local_saved_identity() {
    let (_dir, mut workspace, _, _) = fixture(
        ProviderKind::Virtual,
        vec![record("fake", "Same spelling", "/Case")],
    );
    assert!(annotation(&mut workspace, PaneSide::Left).is_null());
}

#[test]
fn saved_chrome_failed_reattach_does_not_present_the_older_valid_snapshot_as_current() {
    let (_dir, mut workspace, store, _) =
        fixture(ProviderKind::Local, vec![record("old", "Old", "/Case")]);
    std::fs::write(store.path(), "broken TOML [").expect("corrupt");
    assert!(workspace.attach_hotlist_store(store).is_err());
    assert_eq!(
        annotation(&mut workspace, PaneSide::Left)["kind"],
        "unavailable"
    );
}

#[test]
fn saved_chrome_refused_different_store_replacement_preserves_the_active_store() {
    let (_dir, mut workspace, store, _) = fixture(
        ProviderKind::Local,
        vec![record("active", "Active", "/Case")],
    );
    let other_directory = tempfile::tempdir().expect("other directory");
    let other = FavoriteStore::at(other_directory.path().join("invalid.toml"));
    std::fs::write(other.path(), "broken TOML [").expect("invalid replacement");
    assert!(workspace.attach_hotlist_store(other).is_err());
    assert_eq!(
        workspace.hotlist_store().expect("active store").path(),
        store.path()
    );
    assert_eq!(annotation(&mut workspace, PaneSide::Left)["id"], "active");
}

#[test]
fn saved_chrome_navigation_and_real_mutation_undo_recover_without_events() {
    let (_dir, mut workspace, store, _) =
        fixture(ProviderKind::Local, vec![record("first", "First", "/Case")]);
    workspace
        .navigate(PaneSide::Left, path("/case"))
        .expect("navigate");
    assert!(annotation(&mut workspace, PaneSide::Left).is_null());
    workspace
        .hotlist_mutate(helm_api::FavoriteMutationArgs {
            native_variables: Default::default(),
            expected_revision: workspace
                .hotlist_window(0, 0, None)
                .expect("revision")
                .revision,
            mutation: helm_api::FavoriteMutation::Add {
                record: record("new", "New", "/case"),
            },
        })
        .expect("mutation");
    assert_eq!(annotation(&mut workspace, PaneSide::Left)["id"], "new");
    let result = workspace
        .take_favorite_mutation_result()
        .expect("mutation result");
    workspace
        .hotlist_mutate(helm_api::FavoriteMutationArgs {
            native_variables: Default::default(),
            expected_revision: result.revision,
            mutation: helm_api::FavoriteMutation::Undo {
                token: result.undo_token.expect("undo token"),
            },
        })
        .expect("undo");
    assert!(annotation(&mut workspace, PaneSide::Left).is_null());
    assert!(!std::fs::read_to_string(store.path())
        .expect("store")
        .contains("name = \"New\""));
}

#[test]
fn saved_chrome_find_overlay_excludes_saved_underlying_directory_and_close_restores_it() {
    let (_dir, mut workspace, _, _) =
        fixture(ProviderKind::Local, vec![record("first", "First", "/Case")]);
    let registry = helm_core::build_registry().expect("registry");
    for (id, args) in [
        ("find.start", serde_json::json!({"name":"*","root":"/Case"})),
        ("find.feed_to_listbox", serde_json::Value::Null),
    ] {
        helm_core::handle_command(
            &mut workspace,
            &registry,
            helm_api::Command::Execute {
                binding_chord: None,
                id: id.into(),
                args,
            },
        )
        .expect("find command");
    }
    assert!(annotation(&mut workspace, PaneSide::Left).is_null());
    helm_core::handle_command(
        &mut workspace,
        &registry,
        helm_api::Command::Execute {
            binding_chord: None,
            id: "find.close_results".into(),
            args: serde_json::Value::Null,
        },
    )
    .expect("close results");
    assert_eq!(annotation(&mut workspace, PaneSide::Left)["id"], "first");
}

#[test]
fn browse_shared_projection_preserves_global_winner_duplicate_alias_and_group_search() {
    let mut first = record("canonical", "Global first", "/Case");
    first.quick_key = Some(1);
    let mut duplicate = record("duplicate", "Grouped loser", "/Case");
    duplicate.group_id = None;
    duplicate.alias = Some("needle".into());
    duplicate.quick_key = Some(2);
    let (_dir, workspace, _, _) = fixture(ProviderKind::Local, vec![first, duplicate]);
    for source in [
        helm_api::FolderSearchSource::Favorites,
        helm_api::FolderSearchSource::OpenTabs,
    ] {
        let page = workspace
            .folder_search(helm_api::FolderSearchArgs {
                text: "needle Projects".into(),
                source,
                ..Default::default()
            })
            .expect("search aliases from both records");
        assert_eq!(page.rows.len(), 1);
        let row = &page.rows[0];
        assert_eq!(row.favorite_id.as_deref(), Some("canonical"));
        assert_eq!(row.name, "Global first");
        assert_eq!(row.group.as_deref(), Some("Projects"));
        assert_eq!(row.path.as_str(), "/Case");
        assert_eq!(
            row.quick_key,
            if source == helm_api::FolderSearchSource::OpenTabs {
                None
            } else {
                Some(1)
            }
        );
    }
}

#[test]
fn saved_chrome_publication_and_diagnostic_changes_invalidate_existing_pane_events() {
    let (_dir, mut workspace, store, vfs) =
        fixture(ProviderKind::Local, vec![record("first", "First", "/Case")]);
    let events = workspace.subscribe();
    let expected: Vec<_> = [PaneSide::Left, PaneSide::Right]
        .into_iter()
        .map(|side| {
            let tab = workspace.column(side).active();
            let window = tab.file().expect("file").session().query_window(0, 0);
            (side, tab.id(), window.generation, window.total)
        })
        .collect();
    let receive_panes = |initial: bool| {
        let mut seen = std::collections::HashSet::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while seen.len() < expected.len() && std::time::Instant::now() < deadline {
            if let Some(helm_core::TaggedEvent::Listing {
                side,
                tab,
                event: helm_core::WorkspaceEvent::Listing(update),
            }) = events.try_recv()
            {
                if initial
                    && expected
                        .iter()
                        .any(|(expected_side, expected_tab, generation, _)| {
                            side == *expected_side
                                && tab == *expected_tab
                                && update.generation < *generation
                        })
                {
                    continue;
                }
                assert!(
                    expected.contains(&(side, tab, update.generation, update.total)),
                    "payload is the real cached session state"
                );
                seen.insert(tab);
            } else {
                std::thread::yield_now();
            }
        }
        assert_eq!(
            seen.len(),
            expected.len(),
            "both panes must hear the cache publication"
        );
        events.drain();
    };
    // Consume the actual terminal initial listing events before the mutation.
    receive_panes(true);
    let before = vfs.fault_reports();
    workspace
        .hotlist_mutate(helm_api::FavoriteMutationArgs {
            native_variables: Default::default(),
            expected_revision: workspace
                .hotlist_window(0, 0, None)
                .expect("revision")
                .revision,
            mutation: helm_api::FavoriteMutation::Add {
                record: record("new", "New", "/case"),
            },
        })
        .expect("mutation");
    receive_panes(false);
    assert_eq!(annotation(&mut workspace, PaneSide::Right)["id"], "new");
    let result = workspace.take_favorite_mutation_result().expect("receipt");
    workspace
        .hotlist_mutate(helm_api::FavoriteMutationArgs {
            native_variables: Default::default(),
            expected_revision: result.revision,
            mutation: helm_api::FavoriteMutation::Undo {
                token: result.undo_token.expect("undo"),
            },
        })
        .expect("undo");
    receive_panes(false);
    assert!(annotation(&mut workspace, PaneSide::Right).is_null());
    write_store(&store, 8, vec![record("external", "External", "/Case")]);
    workspace.hotlist_refresh().expect("external publication");
    receive_panes(false);
    assert_eq!(annotation(&mut workspace, PaneSide::Left)["id"], "external");
    workspace.hotlist_refresh().expect("unchanged refresh");
    assert!(
        events.try_recv().is_none(),
        "unchanged observation does not invalidate again"
    );
    std::fs::write(store.path(), "broken TOML [").expect("corrupt");
    assert!(workspace.hotlist_refresh().is_err());
    receive_panes(false);
    assert_eq!(
        annotation(&mut workspace, PaneSide::Left)["kind"],
        "unavailable"
    );
    write_store(&store, 9, vec![record("recovered", "Recovered", "/Case")]);
    workspace.hotlist_refresh().expect("recover");
    receive_panes(false);
    assert_eq!(
        annotation(&mut workspace, PaneSide::Left)["id"],
        "recovered"
    );
    assert_eq!(
        vfs.fault_reports(),
        before,
        "publication only invalidates; it never enumerates or probes"
    );
}
