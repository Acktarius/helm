//! Task 2.4 (workspace-network-recovery): exact endpoint/folder recovery and
//! generation-guarded rebind.
//!
//! design.md decision 1: "On reconnect resolve the exact endpoint/mount,
//! open the intended folder, refresh and rebind only valid names/
//! identifiers before enabling file commands. Denied/missing folder is
//! distinct from transport failure and must not trigger reconnect. Go to
//! Home deliberately navigates to the safe local root and discards
//! incompatible selection."
//!
//! Every scenario drives the real production entry points
//! (`Workspace::open_from_session`, `Workspace::capture_open_intent`,
//! `Workspace::navigate_captured_open`, `Workspace::register_remote`,
//! `Command::Navigate`) — never a test-only constructor for the Unavailable
//! state itself.
//!
//! Folder-failure cause classification
//! (`workspace::session_persist::classify_unavailable_cause`) is covered by
//! its own discriminating unit test in `session_persist.rs`, not here: a
//! live missing/denied folder on an already-reachable endpoint is reported
//! asynchronously by the listing session (`workspace::mod::open_session`'s
//! own doc comment — "network targets skip metadata and start their listing
//! immediately; a bad target is then reported by the background listing as
//! `Failed`"), so it cannot be observed through a synchronous
//! `navigate_tab`/restore call the way this file's other scenarios are.
//! Converting an async-`Failed` live route back to Unavailable is out of
//! this task's scope — see the final report for detail.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;

use helm_api::{
    Command, PaneRoute, PaneSide, Query, QueryResult, RemoteRouteIdentity, TabSnapshot,
    UnavailableCause,
};
use helm_core::{
    build_registry, default_keymap, handle_command, handle_query, Location, PaneSession, Session,
    SessionStore, TabSession, Workspace,
};
use helm_testkit::FakeVfs;
use helm_vfs::{LocalProvider, MountTable, VPath, VfsName, VfsProvider};

const HOST: &str = "host.recovery.test";
const PORT: u16 = 22;
const USER: &str = "alice";
const REMOTE_ROOT: &str = "/";

fn identity(relative: &str) -> RemoteRouteIdentity {
    RemoteRouteIdentity::Sftp {
        host: HOST.to_owned(),
        port: PORT,
        username: USER.to_owned(),
        root: REMOTE_ROOT.to_owned(),
        relative_path: relative.to_owned(),
    }
}

/// Deterministic mount root for [`identity`]'s endpoint — the SAME root a
/// real reconnect of that endpoint would produce (`Location::sftp`'s own
/// contract: "id and mount root are deterministic for the same user@host:port
/// + normalized remote start path").
fn mount_root() -> VPath {
    let location = Location::sftp(USER, HOST, PORT, REMOTE_ROOT);
    VPath::from_os_path(&location.root).expect("deterministic sftp mount root")
}

fn retained_path(relative: &str) -> VPath {
    let mut path = mount_root();
    for part in relative.split('/').filter(|s| !s.is_empty()) {
        path.push(VfsName::from(part));
    }
    path
}

fn base_provider() -> Arc<dyn VfsProvider + Send + Sync> {
    Arc::new(
        FakeVfs::builder()
            .dir("/")
            .dir("/local")
            // Group-2 review fix 2: the colliding local file the retained
            // remote selection ("alpha.txt") would rebind against if Home
            // ever resolved it locally instead of discarding it — planted so
            // `explicit_home_navigation_discards_retained_remote_selection`'s
            // `selected_count == 0` assertion can actually fail.
            .file("/local/alpha.txt", 1)
            .build(),
    ) as Arc<dyn VfsProvider + Send + Sync>
}

/// Restore a workspace whose LEFT tab is Unavailable at `target`, retaining
/// `remote`/`cause`/`cursor_name`/`selected_names` exactly as saved — the
/// production restore path (task 2.1/2.2), never a test-only constructor.
fn restore_with_unavailable_left(
    target: &VPath,
    remote: Option<RemoteRouteIdentity>,
    cause: UnavailableCause,
    cursor_name: Option<&str>,
    selected_names: &[&str],
) -> Workspace {
    let session_dir = tempfile::tempdir().expect("session dir");
    let store = SessionStore::at(session_dir.path().join("session.toml"));
    store
        .save(&Session {
            active_side: PaneSide::Left,
            quick_view_enabled: false,
            left: PaneSession {
                active_tab: 0,
                tabs: vec![TabSession {
                    route: PaneRoute::Unavailable {
                        path: target.display().to_string().into(),
                        remote,
                        cause,
                        has_cached_context: false,
                    },
                    cursor_name: cursor_name.map(str::to_owned),
                    selected_names: selected_names.iter().map(|s| (*s).to_owned()).collect(),
                    ..TabSession::default()
                }],
            },
            right: PaneSession {
                active_tab: 0,
                tabs: vec![TabSession::default()],
            },
        })
        .expect("save session fixture");

    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), base_provider());
    Workspace::open_from_session(mounts, store, VPath::root()).expect("restore must open")
}

fn left_active_tab(ws: &mut Workspace) -> TabSnapshot {
    let registry = build_registry().expect("registry");
    let keymap = default_keymap().expect("keymap");
    let snapshot = match handle_query(Some(ws), &registry, &keymap, Query::Workspace)
        .expect("workspace query")
    {
        QueryResult::Workspace(snapshot) => snapshot,
        other => panic!("expected QueryResult::Workspace, got {other:?}"),
    };
    snapshot
        .left
        .tabs
        .into_iter()
        .find(|tab| tab.tab == snapshot.left.active_tab)
        .expect("active tab present in snapshot")
}

fn execute(
    ws: &mut Workspace,
    id: &str,
    args: serde_json::Value,
) -> Result<(), helm_api::ApiError> {
    handle_command(
        ws,
        &build_registry().expect("registry"),
        Command::Execute {
            id: id.to_owned(),
            args,
        },
    )
    .map(|_| ())
}

/// Poll until the tab's listing is complete and any pending rebind has been
/// applied — the same settle shape `apply_pending_session_rebinds`'s own doc
/// comment describes ("safe to call repeatedly; incomplete tabs are left
/// pending").
fn settle_left(ws: &mut Workspace, tab_id: helm_api::TabId) {
    let registry = build_registry().expect("registry");
    let keymap = default_keymap().expect("keymap");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        ws.apply_pending_session_rebinds();
        let complete = match handle_query(
            Some(ws),
            &registry,
            &keymap,
            Query::ListWindow {
                tab: tab_id,
                offset: 0,
                len: 16,
            },
        ) {
            Ok(QueryResult::Window(window)) => window.complete,
            _ => false,
        };
        if complete {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "listing never settled"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// remote-recovery spec, "Reconnect restores the intended folder": the SAME
/// tab leaves Unavailable and lands on its retained relative folder — never
/// the bare mount root — with only the basenames actually found there
/// rebinding.
#[test]
fn exact_endpoint_reconnect_opens_retained_folder_and_rebinds_found_basenames_only() {
    let target = retained_path("team");
    let mut ws = restore_with_unavailable_left(
        &target,
        Some(identity("team")),
        UnavailableCause::UnreachableHost,
        Some("alpha.txt"),
        &["alpha.txt", "ghost.txt"],
    );

    // Fixture: genuinely unavailable before reconnect.
    let before = left_active_tab(&mut ws);
    assert_eq!(
        before.route.file_path(),
        Some(target.display().to_string()).as_deref()
    );
    execute(&mut ws, "cursor.to", serde_json::json!({"index": 0}))
        .expect_err("fixture: still refused before reconnect");

    let intent = ws.capture_open_intent(PaneSide::Left);

    // "Reconnect": a real directory tree, mounted as the SAME deterministic
    // endpoint, whose "team" folder contains one retained name and is
    // missing the other.
    let remote_dir = tempfile::tempdir().expect("remote tempdir");
    std::fs::create_dir_all(remote_dir.path().join("team")).expect("seed team dir");
    std::fs::write(remote_dir.path().join("team/alpha.txt"), b"a").expect("seed alpha.txt");
    let provider = Arc::new(LocalProvider::new(remote_dir.path().to_path_buf()))
        as Arc<dyn VfsProvider + Send + Sync>;
    let location = Location::sftp(USER, HOST, PORT, REMOTE_ROOT);
    let location_id = location.id.clone();
    ws.register_remote(location, provider)
        .expect("register the reconnected remote");

    let navigated = ws
        .navigate_captured_open(intent, &location_id)
        .expect("apply reconnect");
    assert!(
        navigated,
        "the matching endpoint must resolve the captured Unavailable tab"
    );

    let tab = left_active_tab(&mut ws);
    assert_eq!(
        tab.route.file_path(),
        Some(target.display().to_string()).as_deref(),
        "the SAME tab lands on its retained folder, not the bare mount root"
    );
    settle_left(&mut ws, tab.tab);
    execute(&mut ws, "cursor.to", serde_json::json!({"index": 0}))
        .expect("file commands are enabled: the tab left Unavailable");

    let registry = build_registry().expect("registry");
    let keymap = default_keymap().expect("keymap");
    let summary = match handle_query(
        Some(&mut ws),
        &registry,
        &keymap,
        Query::SelectionSummary { tab: tab.tab },
    )
    .expect("selection summary")
    {
        QueryResult::SelectionSummary(summary) => summary,
        other => panic!("expected QueryResult::SelectionSummary, got {other:?}"),
    };
    assert_eq!(
        summary.selected_count, 1,
        "only alpha.txt is present to rebind; ghost.txt must be dropped, got {summary:?}"
    );
}
#[test]
fn late_reconnect_after_the_captured_tab_closed_publishes_nothing() {
    let target = retained_path("team");
    let mut ws = restore_with_unavailable_left(
        &target,
        Some(identity("team")),
        UnavailableCause::UnreachableHost,
        Some("alpha.txt"),
        &["alpha.txt"],
    );
    let intent = ws.capture_open_intent(PaneSide::Left);

    // The tab closes before the reconnect completes: open a second tab
    // (duplicating the Unavailable route, since a pane may never have zero
    // tabs), then close the ORIGINAL captured tab by id — the surviving tab
    // is a different id entirely.
    execute(&mut ws, "tab.new", serde_json::Value::Null).expect("open a second tab");
    execute(
        &mut ws,
        "tab.close",
        serde_json::json!({ "tab": intent.tab.get() }),
    )
    .expect("close the captured tab by id");
    let replaced = left_active_tab(&mut ws);
    assert_ne!(
        replaced.tab, intent.tab,
        "fixture: closing must leave a different tab id active"
    );

    let remote_dir = tempfile::tempdir().expect("remote tempdir");
    std::fs::create_dir_all(remote_dir.path().join("team")).expect("seed team dir");
    std::fs::write(remote_dir.path().join("team/alpha.txt"), b"a").expect("seed alpha.txt");
    let provider = Arc::new(LocalProvider::new(remote_dir.path().to_path_buf()))
        as Arc<dyn VfsProvider + Send + Sync>;
    let location = Location::sftp(USER, HOST, PORT, REMOTE_ROOT);
    let location_id = location.id.clone();
    ws.register_remote(location, provider)
        .expect("register the reconnected remote");

    let navigated = ws
        .navigate_captured_open(intent, &location_id)
        .expect("apply late reconnect");
    assert!(
        !navigated,
        "a reconnect captured from a closed tab must not report a navigation"
    );

    let after = left_active_tab(&mut ws);
    assert_eq!(
        after.tab, replaced.tab,
        "the late completion must not resurrect the closed tab or touch the one that replaced it"
    );
    assert_eq!(
        after.route, replaced.route,
        "the surviving tab must be left exactly as it was before the late reconnect"
    );
}

/// Same guard, the other named trigger: the captured tab still exists but
/// its route changed (an ordinary navigation) before the reconnect
/// completed — the stale generation must not resurrect the old route.
#[test]
fn late_reconnect_after_the_captured_tab_navigated_elsewhere_publishes_nothing() {
    let target = retained_path("team");
    let mut ws = restore_with_unavailable_left(
        &target,
        Some(identity("team")),
        UnavailableCause::UnreachableHost,
        Some("alpha.txt"),
        &["alpha.txt"],
    );
    let intent = ws.capture_open_intent(PaneSide::Left);

    // Explicit Home-style move: the SAME tab navigates to a live local
    // directory, bumping its route generation, before the reconnect
    // completes.
    handle_command(
        &mut ws,
        &build_registry().expect("registry"),
        Command::Navigate {
            path: "/local".to_owned().into(),
        },
    )
    .expect("navigate the captured tab elsewhere");
    let moved = left_active_tab(&mut ws);
    assert_eq!(
        moved.tab, intent.tab,
        "fixture: navigating keeps the same tab id"
    );
    assert_eq!(moved.route, PaneRoute::file("/local"));

    let remote_dir = tempfile::tempdir().expect("remote tempdir");
    std::fs::create_dir_all(remote_dir.path().join("team")).expect("seed team dir");
    std::fs::write(remote_dir.path().join("team/alpha.txt"), b"a").expect("seed alpha.txt");
    let provider = Arc::new(LocalProvider::new(remote_dir.path().to_path_buf()))
        as Arc<dyn VfsProvider + Send + Sync>;
    let location = Location::sftp(USER, HOST, PORT, REMOTE_ROOT);
    let location_id = location.id.clone();
    ws.register_remote(location, provider)
        .expect("register the reconnected remote");

    let navigated = ws
        .navigate_captured_open(intent, &location_id)
        .expect("apply late reconnect");
    assert!(
        !navigated,
        "a stale generation must not report a navigation"
    );

    let after = left_active_tab(&mut ws);
    assert_eq!(
        after.route,
        PaneRoute::file("/local"),
        "the tab must remain exactly where the user navigated it — the late \
         reconnect must not resurrect the old remote route"
    );
}

/// remote-recovery spec / design.md decision 1: "Go to Home deliberately
/// navigates to the safe local root and discards incompatible selection" —
/// the one sanctioned path from Unavailable to local data (never a silent
/// rebind of remote basenames against unrelated local files, the F70
/// hazard).
#[test]
fn explicit_home_navigation_discards_retained_remote_selection() {
    let target = retained_path("team");
    let mut ws = restore_with_unavailable_left(
        &target,
        Some(identity("team")),
        UnavailableCause::UnreachableHost,
        Some("alpha.txt"),
        &["alpha.txt"],
    );

    // `base_provider` plants `/local/alpha.txt` — a local file that happens
    // to share a name with the retained remote selection, the exact
    // collision shape the hazard guards against.

    handle_command(
        &mut ws,
        &build_registry().expect("registry"),
        Command::Navigate {
            path: "/local".to_owned().into(),
        },
    )
    .expect("explicit Home navigates a local root even from an unavailable tab");

    let tab = left_active_tab(&mut ws);
    assert_eq!(
        tab.route,
        PaneRoute::file("/local"),
        "Home must land on the local root, not resolve against the remote destination"
    );

    let registry = build_registry().expect("registry");
    let keymap = default_keymap().expect("keymap");
    let summary = match handle_query(
        Some(&mut ws),
        &registry,
        &keymap,
        Query::SelectionSummary { tab: tab.tab },
    )
    .expect("selection summary")
    {
        QueryResult::SelectionSummary(summary) => summary,
        other => panic!("expected QueryResult::SelectionSummary, got {other:?}"),
    };
    assert_eq!(
        summary.selected_count, 0,
        "the retained remote selection must be discarded, never resolved \
         against the local root, got {summary:?}"
    );
}

/// Group-2 review fix 1: `Tab::reclassify_unavailable` must mark the session
/// dirty, or a later flush can persist the cause it just replaced.
///
/// remote-recovery spec, "Deliberate disconnect": a deliberately disconnected
/// tab must stay disconnected until an explicit connect. If a reclassified
/// cause is lost because nothing marked the session dirty, a restart can
/// restore the tab under its stale, older cause -- and a startup
/// auto-reconnect may then treat it as eligible, the exact behavior the
/// requirement forbids.
///
/// Drives the deliberate-disconnect call site in `network_shares.rs`
/// (`disconnect_network_or_remote`'s "already Unavailable" branch): a
/// Location can stay registered/connected while its one tab is already
/// Unavailable for an unrelated reason (e.g. a folder-specific failure), and
/// an explicit disconnect of that Location must refresh the tab's cause to
/// `DeliberateDisconnect` in place — the exact scenario the production
/// comment above that call site describes. This is the ONLY tab on the
/// mount, so nothing else in the same command call marks the session dirty
/// as a side effect and papers over the bug.
///
/// The test never calls `flush_session` directly — that always captures live
/// state regardless of the dirty flag and would hide the bug. The only
/// flush it relies on is the real `Drop` path (`flush_session_on_drop`),
/// which only writes when something marked the session dirty.
#[test]
fn reclassify_unavailable_on_deliberate_disconnect_persists_through_session_drop() {
    let session_dir = tempfile::tempdir().expect("session dir");
    let store = SessionStore::at(session_dir.path().join("session.toml"));
    let target = retained_path("team");
    store
        .save(&Session {
            active_side: PaneSide::Left,
            quick_view_enabled: false,
            left: PaneSession {
                active_tab: 0,
                tabs: vec![TabSession {
                    route: PaneRoute::Unavailable {
                        path: target.display().to_string().into(),
                        remote: Some(identity("team")),
                        cause: UnavailableCause::UnreachableHost,
                        has_cached_context: false,
                    },
                    ..TabSession::default()
                }],
            },
            right: PaneSession {
                active_tab: 0,
                tabs: vec![TabSession::default()],
            },
        })
        .expect("save session fixture");

    {
        let mut mounts = MountTable::new();
        mounts.mount(VPath::root(), base_provider());
        let mut ws = Workspace::open_from_session(mounts, store.clone(), VPath::root())
            .expect("restore must open");

        // The endpoint stays registered/connected (e.g. the share is still
        // reachable) even though the one tab on it is already Unavailable
        // for a different, prior reason -- the case the "already_unavailable"
        // branch exists for.
        let remote_dir = tempfile::tempdir().expect("remote tempdir");
        let provider = Arc::new(LocalProvider::new(remote_dir.path().to_path_buf()))
            as Arc<dyn VfsProvider + Send + Sync>;
        let location = Location::sftp(USER, HOST, PORT, REMOTE_ROOT);
        let location_id = location.id.clone();
        ws.register_remote(location, provider)
            .expect("register the still-connected remote");

        ws.disconnect_location(&location_id)
            .expect("deliberate disconnect");

        let tab = left_active_tab(&mut ws);
        let PaneRoute::Unavailable { cause, .. } = tab.route else {
            panic!("tab must remain the unavailable route after a deliberate disconnect");
        };
        assert_eq!(
            cause,
            UnavailableCause::DeliberateDisconnect,
            "fixture: the deliberate disconnect must actually reclassify away \
             from the seeded baseline cause (UnreachableHost), or this test \
             cannot tell a fixed reclassify apart from a persisted stale one"
        );
        // `ws` drops here -- the only flush this test relies on.
    }

    let mut mounts = MountTable::new();
    mounts.mount(VPath::root(), base_provider());
    let mut reopened =
        Workspace::open_from_session(mounts, store, VPath::root()).expect("reopen must succeed");
    let restored = left_active_tab(&mut reopened);
    let PaneRoute::Unavailable { cause, .. } = restored.route else {
        panic!("restored tab must still be the unavailable route");
    };
    assert_eq!(
        cause,
        UnavailableCause::DeliberateDisconnect,
        "the DeliberateDisconnect cause reclassify_unavailable set in memory \
         must be the cause that reaches disk -- a session dropped without \
         any other dirty mutation must not silently keep serving the \
         pre-reclassify cause (remote-recovery spec: deliberate disconnect \
         must stay disconnected until explicit connect, which depends on \
         the persisted cause never reverting to a stale one that could make \
         the tab look eligible for startup auto-reconnect again)"
    );
}
