#![allow(clippy::expect_used, clippy::panic)]

use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use helm_api::{
    ProviderKind as ApiProviderKind, SortDirection as ApiSortDirection, SortKey as ApiSortKey,
    TabId,
};
use helm_core::{CoreError, PaneSide, SortDirection, SortKey, Workspace};
use helm_platform::drives::{
    DriveAccess, DriveCache, DriveEntry, DriveProbe, DriveSnapshot, VolumeKind,
};
use helm_testkit::FakeVfs;
use helm_vfs::{LocalProvider, MountTable, VPath, VfsProvider};

fn vp(path: &str) -> VPath {
    VPath::parse(path).expect("valid test path")
}

fn fake_workspace() -> Workspace {
    let vfs = FakeVfs::builder()
        .dir("/")
        .dir("/alpha")
        .dir("/alpha/deep")
        .dir("/beta")
        .file("/alpha/deep/row-that-must-not-leak.txt", 7)
        .build();
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), Arc::new(vfs));
    Workspace::new(mounts, VPath::root(), VPath::root()).expect("workspace opens")
}

#[test]
fn arbitrary_background_tab_projects_its_independent_committed_state_without_activation() {
    let mut workspace = fake_workspace();
    let original = workspace.column(PaneSide::Left).active().id();

    workspace.new_tab(PaneSide::Left).expect("new tab");
    let background = workspace.column(PaneSide::Left).active().id();
    workspace
        .navigate(PaneSide::Left, vp("/alpha/deep"))
        .expect("navigate background");
    workspace.set_sort(SortKey::Size, SortDirection::Desc);
    workspace.quick_filter("*.txt").expect("filter background");

    workspace
        .activate_tab_by_id(original)
        .expect("restore foreground");
    workspace
        .navigate(PaneSide::Left, vp("/beta"))
        .expect("navigate foreground");
    workspace.set_sort(SortKey::Mtime, SortDirection::Asc);
    workspace.quick_filter("other*").expect("filter foreground");

    let before_side = workspace.active_side();
    let before_id = workspace.column(PaneSide::Left).active().id();
    let chrome = workspace
        .pane_chrome(background)
        .expect("background chrome");

    assert_eq!(workspace.active_side(), before_side);
    assert_eq!(workspace.column(PaneSide::Left).active().id(), before_id);
    assert_eq!(chrome.path.as_str(), "/alpha/deep");
    assert_eq!(chrome.sort_key, ApiSortKey::Size);
    assert_eq!(chrome.sort_direction, ApiSortDirection::Desc);
    assert_eq!(chrome.filter.as_deref(), Some("*.txt"));
    assert_eq!(chrome.provider_kind, ApiProviderKind::Virtual);
    assert_eq!(chrome.provider_label, "Virtual");
    assert_eq!(chrome.capacity, None);

    let foreground = workspace.pane_chrome(original).expect("foreground chrome");
    assert_eq!(foreground.path.as_str(), "/beta");
    assert_eq!(foreground.sort_key, ApiSortKey::Mtime);
    assert_eq!(foreground.sort_direction, ApiSortDirection::Asc);
    assert_eq!(foreground.filter.as_deref(), Some("other*"));
}

#[test]
fn breadcrumbs_include_root_and_cumulative_typed_targets_and_shape_has_no_listing_data() {
    let mut workspace = fake_workspace();
    let tab = workspace.column(PaneSide::Left).active().id();
    let root_chrome = workspace.pane_chrome(tab).expect("root chrome");
    assert_eq!(root_chrome.path.as_str(), "/");
    assert_eq!(root_chrome.breadcrumbs.len(), 1);
    assert_eq!(root_chrome.breadcrumbs[0].label, "/");
    assert_eq!(root_chrome.breadcrumbs[0].target.as_str(), "/");

    workspace
        .navigate(PaneSide::Left, vp("/alpha/deep"))
        .expect("nested path");

    let chrome = workspace.pane_chrome(tab).expect("chrome");
    let crumbs: Vec<(&str, &str)> = chrome
        .breadcrumbs
        .iter()
        .map(|crumb| (crumb.label.as_str(), crumb.target.as_str()))
        .collect();
    assert_eq!(
        crumbs,
        vec![("/", "/"), ("alpha", "/alpha"), ("deep", "/alpha/deep")]
    );
    assert_eq!(
        chrome.breadcrumbs.len(),
        vp("/alpha/deep").segments().len() + 1
    );

    let json = serde_json::to_value(&chrome).expect("serializable DTO");
    let object = json.as_object().expect("snapshot object");
    assert_eq!(
        object.keys().map(String::as_str).collect::<Vec<_>>(),
        vec![
            "breadcrumbs",
            "filter",
            "listing_kind",
            "path",
            "provider_kind",
            "provider_label",
            "sort_direction",
            "sort_key"
        ]
    );
    fn assert_no_listing_fields(value: &serde_json::Value) {
        match value {
            serde_json::Value::Object(map) => {
                assert!(!map.contains_key("rows"));
                assert!(!map.contains_key("total"));
                for child in map.values() {
                    assert_no_listing_fields(child);
                }
            }
            serde_json::Value::Array(items) => {
                for child in items {
                    assert_no_listing_fields(child);
                }
            }
            _ => {}
        }
    }
    assert_no_listing_fields(&json);
    assert!(!json.to_string().contains("row-that-must-not-leak"));
}

struct CountingProbe {
    calls: Arc<AtomicUsize>,
    snapshot: DriveSnapshot,
}

impl DriveProbe for CountingProbe {
    fn probe(&self) -> DriveSnapshot {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.snapshot.clone()
    }
}

#[test]
fn pane_chrome_cold_cache_does_not_probe_locations() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().to_path_buf();
    let root_vpath = VPath::from_os_path(&root).expect("root vpath");
    let local: Arc<dyn VfsProvider + Send + Sync> = Arc::new(LocalProvider::new(root.clone()));
    let mut mounts = MountTable::new();
    mounts.mount(root_vpath.clone(), local);

    let calls = Arc::new(AtomicUsize::new(0));
    let known_capacity = (64_000_u64, 24_000_u64);
    let cache = DriveCache::new(Box::new(CountingProbe {
        calls: Arc::clone(&calls),
        snapshot: DriveSnapshot {
            entries: vec![DriveEntry {
                root,
                label: "Would require a probe".into(),
                kind: VolumeKind::Local,
                access: DriveAccess::Reachable,
                total_bytes: Some(known_capacity.0),
                available_bytes: Some(known_capacity.1),
            }],
            errors: vec![],
        },
    }));

    let workspace = Workspace::new_with_drives(mounts, root_vpath.clone(), root_vpath, cache)
        .expect("workspace opens");
    let tab = workspace.column(PaneSide::Left).active().id();
    let chrome = workspace.pane_chrome(tab).expect("chrome");

    assert_eq!(
        calls.load(Ordering::SeqCst),
        0,
        "a cold PaneChrome query must not probe the drive cache"
    );
    assert_eq!(chrome.provider_kind, ApiProviderKind::Local);
    assert_eq!(chrome.provider_label, "Local");
    assert_eq!(chrome.capacity, None);
}

#[test]
fn pane_chrome_non_local_provider_ignores_overlapping_known_capacity_without_probe() {
    let vfs = FakeVfs::builder()
        .dir("/")
        .dir("/overlap")
        .dir("/overlap/pane")
        .build();
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), Arc::new(vfs));

    let calls = Arc::new(AtomicUsize::new(0));
    let overlapping_capacity = (88_000_u64, 33_000_u64);
    let cache = DriveCache::new(Box::new(CountingProbe {
        calls: Arc::clone(&calls),
        snapshot: DriveSnapshot {
            entries: vec![DriveEntry {
                root: "/overlap".into(),
                label: "Overlapping known location".into(),
                kind: VolumeKind::Network,
                access: DriveAccess::Reachable,
                total_bytes: Some(overlapping_capacity.0),
                available_bytes: Some(overlapping_capacity.1),
            }],
            errors: vec![],
        },
    }));
    let _ = cache.read();
    calls.store(0, Ordering::SeqCst);
    let pane_path = vp("/overlap/pane");
    let workspace = Workspace::new_with_drives(mounts, pane_path.clone(), pane_path, cache)
        .expect("workspace opens");
    let tab = workspace.column(PaneSide::Left).active().id();
    let chrome = workspace.pane_chrome(tab).expect("chrome");

    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(chrome.provider_kind, ApiProviderKind::Virtual);
    assert_eq!(chrome.provider_label, "Virtual");
    assert_eq!(chrome.capacity, None);
}

#[test]
fn pane_chrome_reports_longest_mounted_capacity_without_refresh() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().to_path_buf();
    let nested = root.join("network");
    std::fs::create_dir(&nested).expect("nested dir");
    let root_vpath = VPath::from_os_path(&root).expect("root vpath");
    let nested_vpath = VPath::from_os_path(&nested).expect("nested vpath");

    let local: Arc<dyn VfsProvider + Send + Sync> = Arc::new(LocalProvider::new(root.clone()));
    let root_fake = FakeVfs::builder().dir("/").build();
    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), Arc::new(root_fake));
    mounts.mount(root_vpath.clone(), local);

    let calls = Arc::new(AtomicUsize::new(0));
    let root_capacity = (91_000_u64, 37_000_u64);
    let nested_capacity = (43_000_u64, 11_000_u64);
    let cache = DriveCache::new(Box::new(CountingProbe {
        calls: Arc::clone(&calls),
        snapshot: DriveSnapshot {
            entries: vec![
                DriveEntry {
                    root: root.clone(),
                    label: "Local root".into(),
                    kind: VolumeKind::Local,
                    access: DriveAccess::Reachable,
                    total_bytes: Some(root_capacity.0),
                    available_bytes: Some(root_capacity.1),
                },
                DriveEntry {
                    root: nested.clone(),
                    label: "Network refinement".into(),
                    kind: VolumeKind::Network,
                    access: DriveAccess::Reachable,
                    total_bytes: Some(nested_capacity.0),
                    available_bytes: Some(nested_capacity.1),
                },
            ],
            errors: vec![],
        },
    }));
    let _ = cache.read(); // establish the cached-only precondition

    let workspace = Workspace::new_with_drives(mounts, nested_vpath.clone(), root_vpath, cache)
        .expect("workspace opens");
    let tab = workspace.column(PaneSide::Left).active().id();
    let chrome = workspace.pane_chrome(tab).expect("chrome");

    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "pane chrome must not refresh the drive cache"
    );
    assert_eq!(chrome.path.as_str(), nested_vpath.display());
    assert_eq!(chrome.provider_kind, ApiProviderKind::Network);
    assert_eq!(chrome.provider_label, "Network refinement");
    let capacity = chrome.capacity.expect("known mounted capacity");
    assert_eq!(capacity.total_bytes, nested_capacity.0);
    assert_eq!(capacity.available_bytes, nested_capacity.1);
    assert_ne!(
        (capacity.total_bytes, capacity.available_bytes),
        root_capacity,
        "capacity must come from the same longest match as provider identity"
    );
}

#[test]
fn pane_chrome_omits_capacity_when_longest_match_is_unknown() {
    let temp = tempfile::tempdir().expect("tempdir");
    let root = temp.path().to_path_buf();
    let nested = root.join("unknown-capacity");
    std::fs::create_dir(&nested).expect("nested dir");
    let root_vpath = VPath::from_os_path(&root).expect("root vpath");
    let nested_vpath = VPath::from_os_path(&nested).expect("nested vpath");

    let local: Arc<dyn VfsProvider + Send + Sync> = Arc::new(LocalProvider::new(root.clone()));
    let mut mounts = MountTable::new();
    mounts.mount(root_vpath.clone(), local);

    let known_root_capacity = (72_000_u64, 28_000_u64);
    let cache = DriveCache::new(Box::new(CountingProbe {
        calls: Arc::new(AtomicUsize::new(0)),
        snapshot: DriveSnapshot {
            entries: vec![
                DriveEntry {
                    root: root.clone(),
                    label: "Known root".into(),
                    kind: VolumeKind::Local,
                    access: DriveAccess::Reachable,
                    total_bytes: Some(known_root_capacity.0),
                    available_bytes: Some(known_root_capacity.1),
                },
                DriveEntry {
                    root: nested.clone(),
                    label: "Unknown nested".into(),
                    kind: VolumeKind::Local,
                    access: DriveAccess::Unknown,
                    total_bytes: None,
                    available_bytes: None,
                },
            ],
            errors: vec![],
        },
    }));
    let _ = cache.read(); // make the unknown longest match part of the cache

    let workspace = Workspace::new_with_drives(mounts, nested_vpath.clone(), nested_vpath, cache)
        .expect("workspace opens");
    let tab = workspace.column(PaneSide::Left).active().id();
    let chrome = workspace.pane_chrome(tab).expect("chrome");

    assert_eq!(chrome.provider_label, "Unknown nested");
    assert_eq!(chrome.capacity, None);
}

#[test]
fn unknown_tab_and_invalid_mount_fail_closed_with_existing_typed_errors() {
    let workspace = fake_workspace();
    let unknown = workspace
        .pane_chrome(TabId::new(999))
        .expect_err("unknown tab");
    assert!(matches!(unknown, CoreError::UnknownTab(999)));

    let tab = workspace.column(PaneSide::Left).active().id();
    workspace.mounted_provider().unmount(&VPath::root());
    let invalid = workspace.pane_chrome(tab).expect_err("unmounted path");
    assert!(matches!(
        invalid,
        CoreError::Vfs(helm_vfs::VfsError::NoMount { .. })
    ));
}
