//! Workspace-level parent exclusion for whole-selection summaries.
//! The fold already honours `SelectionEntryInput::is_parent`; this file
//! proves the production listing walk sets that flag via
//! `is_synthetic_parent` (basename fallback until pane-parent-entry).
#![allow(clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use helm_api::{Query, QueryResult, SelectionSummary, TabId};
use helm_core::{build_registry, default_keymap, handle_query, PaneSide, Workspace};
use helm_testkit::FakeVfs;
use helm_vfs::{MountTable, VPath, VfsName};

fn wait_complete(workspace: &Workspace) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !workspace
        .column(PaneSide::Left)
        .active()
        .file()
        .expect("file fixture")
        .session()
        .is_complete()
    {
        assert!(Instant::now() < deadline, "left listing never completed");
        std::thread::yield_now();
    }
}

fn open_workspace(vfs: FakeVfs) -> Workspace {
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), Arc::new(vfs));
    let workspace = Workspace::new(mounts, VPath::root(), VPath::root()).expect("workspace opens");
    wait_complete(&workspace);
    workspace
}

fn query_summary(workspace: &mut Workspace, tab: TabId) -> SelectionSummary {
    let result = handle_query(
        Some(workspace),
        &build_registry().expect("registry"),
        &default_keymap().expect("keymap"),
        Query::SelectionSummary { tab },
    )
    .expect("selection summary query");
    match result {
        QueryResult::SelectionSummary(summary) => summary,
        other => panic!("expected SelectionSummary, got {other:?}"),
    }
}

/// A conventional parent basename in the selected set must not inflate
/// count or bytes. The decoy size differs from every kept file so a
/// missing helper call cannot hide behind the ordinary total.
#[test]
fn conventional_parent_basename_is_excluded_from_workspace_summaries() {
    let kept = 17_u64;
    let other = 8_u64;
    let parent_decoy = 999_u64;
    let parent = "..";
    let vfs = FakeVfs::builder()
        .dir("/")
        .file("/keep.txt", kept)
        .file("/other.txt", other)
        .file_named("/", VfsName::from(parent), parent_decoy)
        .build();
    let mut workspace = open_workspace(vfs);
    let tab = workspace.column(PaneSide::Left).active().id();

    let window = workspace
        .column(PaneSide::Left)
        .active()
        .file()
        .expect("file fixture")
        .query_window(0, 32);
    assert!(
        window.rows.iter().any(|row| row.name == parent),
        "fixture must list the parent-named row"
    );

    workspace.select_all().expect("select all");

    let marked = workspace
        .column(PaneSide::Left)
        .active()
        .file()
        .expect("file fixture")
        .query_window(0, 32);
    assert!(
        marked
            .rows
            .iter()
            .any(|row| row.name == parent && row.selected),
        "select.all still marks the basename until pane-parent-entry; summary must exclude it anyway"
    );

    let ordinary_sizes = [kept, other];
    let expected_count = ordinary_sizes.len() as u64;
    let expected_bytes: u64 = ordinary_sizes.iter().copied().sum();
    let summary = query_summary(&mut workspace, tab);
    assert_eq!(summary.selected_count, expected_count);
    assert_eq!(summary.hidden_selected_count, 0);
    assert_eq!(
        summary.known_bytes, expected_bytes,
        "parent decoy bytes ({parent_decoy}) must not join kept ({kept}) + other ({other})"
    );
    assert_eq!(summary.unknown_size_count, 0);
}
