//! Task 1.2 regressions for folder suggestions.
//! Each later task that implements the behaviour makes its test pass.
//!
//! Visits surviving a fresh workspace, excluded folders, corruption recovery
//! and turn-off deletion need a suggestions store the public `Workspace` API
//! does not attach yet. Those regressions live in
//! `apps/helm-cli/tests/folder_suggestions_regressions.rs`.
#![allow(clippy::expect_used)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use helm_api::{FavoriteRecord, FolderSearchArgs, PaneSide};
use helm_core::{favorite_local_target, FavoriteStore, Workspace};
use helm_testkit::FakeVfs;
use helm_vfs::{MountTable, VPath};

fn record(id: &str, name: &str, path: &str) -> FavoriteRecord {
    FavoriteRecord::folder(
        id,
        name,
        favorite_local_target(&VPath::parse(path).expect("path")),
    )
}

fn wait_until_listed(workspace: &Workspace, side: PaneSide) {
    let session = workspace
        .column(side)
        .active()
        .file()
        .expect("file tab")
        .session();
    let until = Instant::now() + Duration::from_secs(5);
    while !session.is_complete() && Instant::now() < until {
        std::thread::yield_now();
    }
    assert!(
        session.is_complete(),
        "listing must finish before the query"
    );
}

/// Suggested is a learned source after the saved favorites, not a reordering of them.
#[test]
fn suggested_appears_after_favorites_without_reordering_them() {
    #[derive(serde::Serialize)]
    struct Document {
        version: u32,
        revision: u64,
        favorite: Vec<FavoriteRecord>,
        group: Vec<helm_api::FavoriteGroup>,
    }

    let dir = tempfile::tempdir().expect("directory");
    let store = FavoriteStore::at(dir.path().join("hotlist.toml"));
    std::fs::write(
        store.path(),
        toml::to_string(&Document {
            version: 2,
            revision: 1,
            favorite: vec![
                record("fav-a", "Alpha", "/fav-a"),
                record("fav-b", "Beta", "/fav-b"),
            ],
            group: Vec::new(),
        })
        .expect("favorites document"),
    )
    .expect("seed favorites");

    let vfs = Arc::new(
        FakeVfs::builder()
            .dir("/fav-a")
            .dir("/fav-b")
            .dir("/projects")
            .build()
            .with_kind(helm_vfs::ProviderKind::Local),
    );
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), vfs);
    let mut workspace = Workspace::new(
        mounts,
        VPath::parse("/fav-a").expect("left"),
        VPath::parse("/fav-b").expect("right"),
    )
    .expect("workspace");
    wait_until_listed(&workspace, PaneSide::Left);
    workspace
        .attach_hotlist_store(store)
        .expect("attach favorites");
    workspace
        .navigate(PaneSide::Left, VPath::parse("/projects").expect("visit"))
        .expect("visit /projects");
    wait_until_listed(&workspace, PaneSide::Left);

    let page = workspace
        .folder_search(FolderSearchArgs {
            text: String::new(),
            ..Default::default()
        })
        .expect("folder query");
    let favorite_ids: Vec<_> = page
        .rows
        .iter()
        .filter_map(|row| row.favorite_id.clone())
        .collect::<Vec<_>>();
    let visited_at = page
        .rows
        .iter()
        .position(|row| row.path.as_str() == "/projects");
    let visited_json = serde_json::to_string(
        &page
            .rows
            .iter()
            .find(|row| row.path.as_str() == "/projects"),
    )
    .unwrap_or_default();

    assert!(
        favorite_ids == ["fav-a".to_string(), "fav-b".to_string()]
            && visited_at.is_some_and(|index| index >= favorite_ids.len())
            && visited_json.contains("suggested"),
        "Suggested must appear after favorites without reordering them: \
         fav-a then fav-b must stay in saved order, and /projects must carry \
         the Suggested source. favorites={favorite_ids:?} visited_at={visited_at:?} \
         row={visited_json}"
    );
}
