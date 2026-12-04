#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use helm_api::{
    Command, Event, FolderTreeLayout, FolderTreeNodeKind, FolderTreeNodeState, FolderTreeResult,
    FolderTreeStatus, FolderTreeView, Query, QueryResult,
};
use helm_core::{
    build_registry, default_keymap, handle_command, handle_query, to_api_event, EventSubscription,
    Keymap, PaneSide, Registry, Workspace,
};
use helm_testkit::{FakeVfs, FaultRule, OpKind};
use helm_vfs::{MountTable, ProviderKind, VPath};
use serde_json::{json, Value};

const TIMEOUT: Duration = Duration::from_secs(10);

fn path(value: &str) -> VPath {
    VPath::parse(value).unwrap()
}

fn until<T>(mut ready: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        if let Some(value) = ready() {
            return value;
        }
        assert!(Instant::now() < deadline, "work did not settle");
        std::thread::yield_now();
    }
}

struct Fixture {
    workspace: Workspace,
    registry: Registry<Workspace>,
    keymap: Keymap,
}

impl Fixture {
    fn new(provider: FakeVfs) -> Self {
        let mut mounts = MountTable::new();
        mounts.mount(VPath::root(), Arc::new(provider));
        Self {
            workspace: Workspace::new(mounts, path("/work"), path("/other")).unwrap(),
            registry: build_registry().unwrap(),
            keymap: default_keymap().unwrap(),
        }
    }

    fn exec(&mut self, id: &str, args: Value) {
        handle_command(
            &mut self.workspace,
            &self.registry,
            Command::Execute {
                id: id.into(),
                args,
                binding_chord: None,
            },
        )
        .unwrap();
    }

    fn window(&mut self, view: FolderTreeView, offset: usize, len: usize) -> FolderTreeResult {
        let QueryResult::FolderTree(window) = handle_query(
            Some(&mut self.workspace),
            &self.registry,
            &self.keymap,
            Query::FolderTree { view, offset, len },
        )
        .unwrap() else {
            unreachable!("folder tree query must return a tree window");
        };
        window
    }

    fn settled(&mut self, view: FolderTreeView, len: usize) -> FolderTreeResult {
        until(|| {
            let window = self.window(view, 0, len);
            (window.pending_loads == 0).then_some(window)
        })
    }
}

fn next_matching(events: &EventSubscription, mut matches: impl FnMut(&Event) -> bool) -> Event {
    until(|| {
        while let Some(event) = events.try_recv() {
            if let Some(event) = to_api_event(event).filter(&mut matches) {
                return Some(event);
            }
        }
        None
    })
}

#[test]
fn folder_tree_api_bounds_the_window_and_reports_the_followed_route() {
    let folders: Vec<_> = (0..400).map(|i| format!("/work/folder{i}")).collect();
    let mut builder = FakeVfs::builder().dir("/work").dir("/other");
    for folder in &folders {
        builder = builder.dir(folder);
    }
    let mut fixture = Fixture::new(builder.build());
    fixture.exec("tree.focus", Value::Null);
    let view = FolderTreeView::Shared;
    let root = fixture.settled(view, 1);
    let parent_rows = root.cursor_index.unwrap() + 1;
    fixture.exec("tree.expand", json!({"view":"shared","path":"/work"}));
    let window = fixture.settled(view, 1000);
    assert_eq!(window.rows.len(), 256);
    // At the root, /other is also visible. Below /work all fixture folders are visible.
    assert_eq!(window.total, parent_rows + folders.len());
    assert_eq!(window.status, FolderTreeStatus::Folder);
    assert!(!window.root_label.is_empty());
    assert_eq!(window.root_path.as_str(), "/");
    assert_eq!(window.followed_pane, PaneSide::Left);
    assert_eq!(
        window.followed_tab,
        fixture.workspace.column(PaneSide::Left).active().id()
    );
    assert!(window.focused);
    let followed = &window.rows[window.cursor_index.unwrap()];
    assert!(followed.is_followed && followed.has_cursor && followed.is_expanded);
    assert_eq!(followed.state, FolderTreeNodeState::Expanded);
    let child = &window.rows[parent_rows];
    assert!(!child.node_id.is_empty());
    assert_eq!(child.name, "folder0");
    assert_eq!(child.path.as_str(), folders[0]);
    assert_eq!(child.depth, followed.depth + 1);
    assert_eq!(child.kind, FolderTreeNodeKind::Folder);
    assert!(!child.is_hidden);
    assert!(!child.is_followed && !child.has_cursor);
    assert_eq!(child.state, FolderTreeNodeState::NotLoaded);
    let tail = fixture.window(view, 256, 1000);
    assert_eq!(tail.total, window.total);
    assert_eq!(tail.rows.len(), window.total - 256);

    fixture.exec("locations.browse_network", json!({"pane":"left"}));
    let network = fixture.window(view, 0, 1000);
    assert_eq!(network.status, FolderTreeStatus::NoFolderTree);
    assert_eq!(network.total, 0);
    assert!(network.rows.is_empty());
    assert_eq!(network.cursor_index, None);
}

#[test]
fn folder_tree_api_completion_and_listing_use_the_same_ordered_subscription() {
    let (hang, gate) = FaultRule::hang(OpKind::List);
    let matching_files = ["/next/one", "/next/two", "/next/three"];
    let barrier_files = [
        "/barrier/one",
        "/barrier/two",
        "/barrier/three",
        "/barrier/four",
    ];
    let mut builder = FakeVfs::builder()
        .dir("/work")
        .dir("/work/child")
        .dir("/other")
        .dir("/next")
        .dir("/barrier");
    for file in matching_files.into_iter().chain(barrier_files) {
        builder = builder.file(file, 1);
    }
    let provider = builder.build();
    provider.schedule(hang.on_path(&path("/work")));
    // Keep /work's initial pane listing out of the gated tree load.
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), Arc::new(provider));
    let mut fixture = Fixture {
        workspace: Workspace::new(mounts, path("/other"), path("/other")).unwrap(),
        registry: build_registry().unwrap(),
        keymap: default_keymap().unwrap(),
    };
    fixture
        .workspace
        .set_folder_tree_layout(FolderTreeLayout::Shared);
    let view = FolderTreeView::Shared;
    fixture.settled(view, 100);
    fixture.exec("tree.expand", json!({"view":"shared","path":"/work"}));
    let entered = gate.wait_until_entered(TIMEOUT);
    if !entered {
        gate.release();
    }
    assert!(entered, "tree provider did not enter the gate");
    let loading = fixture.window(view, 0, 100);
    assert_eq!(loading.pending_loads, 1);
    assert!(!loading.rows.iter().any(|row| row.name == "child"));
    let events = fixture.workspace.subscribe();
    fixture
        .workspace
        .navigate(PaneSide::Right, path("/next"))
        .unwrap();
    let tab = fixture.workspace.column(PaneSide::Right).active().id();
    next_matching(&events, |event| {
        matches!(event, Event::ListingUpdated { pane: PaneSide::Right, tab: id, total, .. }
            if *id == tab && *total == matching_files.len() as u64)
    });
    gate.release();
    let event = next_matching(&events, |event| {
        matches!(
            event, Event::FolderTreeChanged { view: FolderTreeView::Shared, generation }
            if *generation > loading.generation
        )
    });
    let Event::FolderTreeChanged { generation, .. } = event else {
        unreachable!();
    };
    assert_eq!(
        serde_json::to_value(event).unwrap(),
        json!({"FolderTreeChanged":{"view":"shared","generation":generation}})
    );
    let loaded = fixture.window(view, 0, 100);
    assert_eq!(loaded.generation, generation);
    assert_eq!(loaded.pending_loads, 0);
    assert!(loaded.rows.iter().any(|row| row.name == "child"));
    // Wait for a later listing on the same bus so a duplicate sent by the
    // re-query cannot still be sitting in the bus's input queue.
    fixture
        .workspace
        .navigate(PaneSide::Right, path("/barrier"))
        .unwrap();
    next_matching(&events, |event| {
        assert!(!matches!(
            event, Event::FolderTreeChanged { view: FolderTreeView::Shared, generation: next }
            if *next >= generation
        ));
        matches!(event, Event::ListingUpdated { pane: PaneSide::Right, tab: id, total, .. }
            if *id == tab && *total == barrier_files.len() as u64)
    });
}

#[test]
fn folder_tree_api_archive_unmount_removes_nodes_from_each_window() {
    let archive_root = path("/work/backup.zip");
    let mut fixture = Fixture::new(
        FakeVfs::builder()
            .dir("/work")
            .dir("/other")
            .file(&archive_root.display(), 1)
            .build(),
    );
    let archive = Arc::new(
        FakeVfs::builder()
            .dir("/child")
            .build()
            .with_kind(ProviderKind::Archive),
    );
    let mounts = fixture.workspace.mounted_provider();
    mounts.mount(archive_root.clone(), archive.clone());
    fixture
        .workspace
        .navigate(PaneSide::Left, archive_root.clone())
        .unwrap();
    fixture
        .workspace
        .set_folder_tree_layout(FolderTreeLayout::Shared);
    fixture.exec("tree.pane_toggle", Value::Null);
    let tab = fixture.workspace.column(PaneSide::Left).active().id();
    let tab_view = FolderTreeView::Tab(tab);
    let views = [FolderTreeView::Shared, tab_view];
    for (view, command_view) in views
        .into_iter()
        .zip(["shared".into(), format!("tab:{}", tab.get())])
    {
        fixture.settled(view, 100);
        fixture.exec(
            "tree.expand",
            json!({"view":command_view,"path":archive_root.display()}),
        );
        let window = fixture.settled(view, 100);
        assert!(window
            .rows
            .iter()
            .any(|row| row.kind == FolderTreeNodeKind::Archive));
        assert!(window.rows.iter().any(|row| row.name == "child"));
    }
    let archive_reads = archive.call_count(OpKind::List);
    fixture.workspace.parent().unwrap();
    for view in views {
        let window = fixture.settled(view, 100);
        assert!(window
            .rows
            .iter()
            .all(|row| !row.path.as_str().starts_with(&archive_root.display())));
    }
    assert_eq!(archive.call_count(OpKind::List), archive_reads);
}
