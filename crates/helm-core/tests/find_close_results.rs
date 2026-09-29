//! `find.close_results`: leave one tab's find-results overlay without
//! navigating (change `workspace-find-redesign`, `find-files` requirement
//! "Find results can be closed for one tab without navigation", task 1.3).
//!
//! Written RED, before the command existed: every test here dispatches
//! `find.close_results` through the real wire path (`Command::Execute` →
//! registry), so until the command is registered each test fails on the
//! dispatch itself rather than on a compile error — only this test binary is
//! affected.
//!
//! What the tests pin, and how each one refuses a no-op or wrong-target
//! handler:
//!
//! * **State is restored, not recreated.** The directory state (path, cursor,
//!   selection, filter, sort, history) is captured *before* the feed and
//!   compared after close, and the directory window's `source_id` — the
//!   listing session's identity, which `frontend-api` requires to differ for
//!   a replacement session — must be the same one. A handler that
//!   re-navigates or refreshes opens a new session (new `source_id`) or
//!   records history; one that does nothing leaves the tab fed.
//! * **Exact addressing.** Every addressed-tab test keeps a *different* tab
//!   fed and active at dispatch, so a handler that ignores `tab_id` (or
//!   resolves it by column index) closes the wrong overlay and fails.
//! * **Stale overlay.** The marker left after `find.cancel` is observable
//!   only once a new search exists (pane chrome then revives it), so the test
//!   starts a second search after the close and requires ordinary chrome.
//!
//! `find.close_results` args are built in one place, [`close_args`], as the
//! spec's optional opaque `tab_id`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use helm_api::{
    ApiError, ApiErrorKind, Command, ListingKind, PaneChromeSnapshot, PaneRoute, PaneSide, Query,
    QueryResult, TabId, VPathRepr, WindowResult,
};
use helm_core::{
    build_registry, default_keymap, handle_command, handle_query, Keymap, ListingSession, Registry,
    Workspace,
};
use helm_testkit::FakeVfs;
use helm_vfs::{MountTable, VPath};
use serde_json::{json, Value};

// ------------------------------------------------------------- fixtures ---

/// The directory whose state the tests preserve.
const HOME: &str = "/here";
/// Find root and the name pattern: every hit lives outside [`HOME`], so a hit
/// path can never be mistaken for a restored directory entry.
const FIND_ROOT: &str = "/elsewhere";
const FIND_PATTERN: &str = "*.log";

fn vp(path: &str) -> VPath {
    VPath::parse(path).expect("valid test path")
}

/// `/here` holds three files of distinct sizes and a folder; `/elsewhere`
/// holds the only `*.log` files, in two directories.
fn fixture() -> FakeVfs {
    FakeVfs::builder()
        .dir("/")
        .dir(HOME)
        .dir("/here/sub")
        .file_with_content("/here/a.txt", b"alpha".to_vec())
        .file_with_content("/here/b.txt", b"bravo bravo bravo".to_vec())
        .file_with_content("/here/c.txt", b"charlie charlie".to_vec())
        .dir(FIND_ROOT)
        .dir("/elsewhere/deep")
        .file_with_content("/elsewhere/one.log", b"first hit".to_vec())
        .file_with_content("/elsewhere/deep/two.log", b"second hit".to_vec())
        .build()
}

fn wait_listing(session: &ListingSession) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !session.is_complete() && Instant::now() < deadline {
        std::thread::yield_now();
    }
    assert!(session.is_complete(), "listing never completed");
}

struct Wire {
    ws: Workspace,
    registry: Registry<Workspace>,
    keymap: Keymap,
}

impl Wire {
    /// Both panes open at `/`; the left pane is active.
    fn new() -> Self {
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), Arc::new(fixture()));
        let ws = Workspace::new(table, vp("/"), vp("/")).expect("workspace");
        let mut wire = Self {
            ws,
            registry: build_registry().expect("registry"),
            keymap: default_keymap().expect("keymap"),
        };
        wire.settle_side(PaneSide::Left);
        wire.settle_side(PaneSide::Right);
        wire
    }

    fn settle_side(&mut self, side: PaneSide) {
        wait_listing(
            self.ws
                .column(side)
                .active()
                .file()
                .expect("file tab")
                .session(),
        );
    }

    fn exec(&mut self, id: &str, args: Value) -> Result<Option<QueryResult>, ApiError> {
        handle_command(
            &mut self.ws,
            &self.registry,
            Command::Execute {
                id: id.to_owned(),
                args,
            },
        )
    }

    fn run(&mut self, id: &str, args: Value) {
        if let Err(err) = self.exec(id, args.clone()) {
            panic!("{id} {args} failed: {err:?}");
        }
    }

    fn ask(&mut self, query: Query) -> QueryResult {
        handle_query(Some(&mut self.ws), &self.registry, &self.keymap, query)
            .expect("query must answer")
    }

    fn active_tab(&self, side: PaneSide) -> TabId {
        self.ws.column(side).active().id()
    }

    /// Point the active pane at `path` the way a frontend navigates (one
    /// history entry), and wait for the listing.
    fn navigate(&mut self, path: &str) {
        handle_command(
            &mut self.ws,
            &self.registry,
            Command::Navigate {
                path: VPathRepr::from(path),
            },
        )
        .expect("navigate");
        self.settle_side(self.ws.active_side());
    }

    fn window(&mut self, tab: TabId) -> WindowResult {
        match self.ask(Query::ListWindow {
            tab,
            offset: 0,
            len: 100,
        }) {
            QueryResult::Window(window) => window,
            other => panic!("ListWindow answered {other:?}"),
        }
    }

    /// Pane chrome read WITHOUT the stale-overlay reconciliation a
    /// `ListWindow` performs.
    fn chrome(&self, tab: TabId) -> PaneChromeSnapshot {
        self.ws.pane_chrome(tab).expect("pane chrome")
    }

    fn index_of(&mut self, tab: TabId, name: &str) -> u64 {
        self.window(tab)
            .rows
            .iter()
            .position(|row| row.name == name)
            .unwrap_or_else(|| panic!("{name} is not listed")) as u64
    }

    fn start_find(&mut self) {
        self.run(
            "find.start",
            json!({ "name": FIND_PATTERN, "root": FIND_ROOT }),
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        while !self.ws.find_session().expect("find session").is_complete()
            && Instant::now() < deadline
        {
            std::thread::yield_now();
        }
        assert!(
            self.ws.find_session().expect("find session").is_complete(),
            "find never completed"
        );
    }

    fn find_window(&mut self) -> WindowResult {
        match self.ask(Query::Find {
            offset: 0,
            len: 100,
        }) {
            QueryResult::Find(result) => result.window,
            other => panic!("Query::Find answered {other:?}"),
        }
    }

    /// Activate `tab` and feed it the current find session.
    fn feed(&mut self, tab: TabId) {
        self.run("tab.activate", json!({ "tab": tab.get() }));
        self.run("find.feed_to_listbox", Value::Null);
    }

    fn close_results(&mut self, tab: Option<TabId>) -> Result<Option<QueryResult>, ApiError> {
        self.exec("find.close_results", close_args(tab))
    }

    fn is_fed(&self, tab: TabId) -> bool {
        self.chrome(tab).listing_kind == ListingKind::FindResults
    }
}

/// `find.close_results` arguments: the spec's optional opaque `tab_id`.
fn close_args(tab: Option<TabId>) -> Value {
    match tab {
        Some(tab) => json!({ "tab_id": tab.get() }),
        None => Value::Null,
    }
}

/// Everything a tab's directory view is made of, read through the wire.
#[derive(Debug, Clone, PartialEq)]
struct DirectoryState {
    route: PaneRoute,
    history_back: Vec<PaneRoute>,
    history_forward: Vec<PaneRoute>,
    source_id: u64,
    rows: Vec<(String, bool)>,
    cursor_index: Option<u64>,
    listing_kind: ListingKind,
    filter: Option<String>,
    sort: (helm_api::SortKey, helm_api::SortDirection),
}

fn directory_state(wire: &mut Wire, tab: TabId) -> DirectoryState {
    let window = wire.window(tab);
    let chrome = wire.chrome(tab);
    let found = wire.ws.find_tab(tab).expect("tab is open");
    DirectoryState {
        route: found.route(),
        history_back: found.history().back().to_vec(),
        history_forward: found.history().forward().to_vec(),
        source_id: window.source_id,
        rows: window
            .rows
            .iter()
            .map(|row| (row.name.clone(), row.selected))
            .collect(),
        cursor_index: window.cursor_index,
        listing_kind: chrome.listing_kind,
        filter: chrome.filter,
        sort: (chrome.sort_key, chrome.sort_direction),
    }
}

/// Give the active tab of the left pane real directory state: one history
/// entry (`/` → `/here`), a sort, a filter, one selected file and the cursor
/// on the last row.
fn prepare_left_directory(wire: &mut Wire) -> TabId {
    wire.ws.set_active_side(PaneSide::Left);
    wire.navigate(HOME);
    let tab = wire.active_tab(PaneSide::Left);
    wire.run("view.sort", json!({ "key": "Size", "direction": "Desc" }));
    wire.run("nav.quick_filter", json!({ "pattern": "txt" }));
    let selected = wire.index_of(tab, "c.txt");
    wire.run("select.toggle_at", json!({ "index": selected }));
    // The last row, so a restore that resets the cursor to the first row
    // cannot pass for one that keeps it.
    let last = wire.window(tab).rows.len().saturating_sub(1) as u64;
    assert!(last > 0, "fixture must list more than one row");
    wire.run("cursor.to", json!({ "index": last }));
    tab
}

// ---------------------------------------------------------------- tests ---

#[test]
fn close_results_restores_the_same_directory_session_and_state() {
    let mut wire = Wire::new();
    let tab = prepare_left_directory(&mut wire);
    let before = directory_state(&mut wire, tab);
    assert_eq!(
        before.history_back.len(),
        1,
        "fixture must have a history entry to preserve"
    );
    assert!(
        before.rows.iter().any(|(_, selected)| *selected),
        "fixture must have a selection to preserve"
    );

    wire.start_find();
    let find_before = wire.find_window();
    assert!(find_before.total > 0, "fixture search must have hits");
    wire.feed(tab);
    // The overlay really is in place: the fed window is the find session's.
    let fed = wire.window(tab);
    assert_eq!(fed.source_id, find_before.source_id, "tab must be fed");
    assert!(wire.is_fed(tab));
    // Move the find-results cursor so the overlay has state of its own.
    wire.run("cursor.down", Value::Null);

    wire.close_results(Some(tab))
        .expect("find.close_results must succeed on a fed tab");

    let after = directory_state(&mut wire, tab);
    assert_eq!(
        after, before,
        "closing results must restore the untouched directory state — same \
         listing session (source_id), route, history, rows/selection, \
         cursor, filter and sort"
    );
    assert_eq!(after.listing_kind, ListingKind::Directory);

    // The shared search survives and still answers with the same session.
    let find_after = wire.find_window();
    assert_eq!(find_after.source_id, find_before.source_id);
    assert_eq!(find_after.total, find_before.total);
}

#[test]
fn closing_one_fed_tab_leaves_the_other_fed_and_active() {
    let mut wire = Wire::new();
    let left = wire.active_tab(PaneSide::Left);
    let right = wire.active_tab(PaneSide::Right);
    wire.start_find();
    let search = wire.find_window();
    wire.feed(left);
    wire.feed(right);
    assert_eq!(wire.ws.active_side(), PaneSide::Right);
    assert!(wire.is_fed(left) && wire.is_fed(right));

    // Address the INACTIVE pane's tab while the active one is also fed.
    wire.close_results(Some(left))
        .expect("find.close_results must accept an inactive pane's tab");

    assert!(!wire.is_fed(left), "the addressed tab must leave results");
    assert!(wire.is_fed(right), "the other fed tab must stay fed");
    assert_eq!(
        wire.window(right).source_id,
        search.source_id,
        "the other tab must still serve the shared search"
    );
    assert_eq!(
        wire.ws.active_side(),
        PaneSide::Right,
        "closing an inactive pane's results must not move active-pane focus"
    );
    assert_eq!(wire.active_tab(PaneSide::Right), right);
    let still = wire.find_window();
    assert_eq!(still.source_id, search.source_id);
    assert_eq!(still.total, search.total);
}

#[test]
fn omitted_tab_id_addresses_the_active_tab_at_dispatch() {
    let mut wire = Wire::new();
    let left = wire.active_tab(PaneSide::Left);
    let right = wire.active_tab(PaneSide::Right);
    wire.start_find();
    wire.feed(left);
    wire.feed(right);
    assert_eq!(wire.ws.active_side(), PaneSide::Right);

    wire.close_results(None)
        .expect("find.close_results without args must address the active tab");

    assert!(!wire.is_fed(right), "the active tab must leave results");
    assert!(wire.is_fed(left), "the inactive fed tab must stay fed");
}

#[test]
fn a_moved_inactive_tab_is_addressed_by_identity_not_position() {
    let mut wire = Wire::new();
    let first = wire.active_tab(PaneSide::Left);
    wire.run("tab.new", Value::Null);
    wire.settle_side(PaneSide::Left);
    let middle = wire.active_tab(PaneSide::Left);
    wire.run("tab.new", Value::Null);
    wire.settle_side(PaneSide::Left);
    let last = wire.active_tab(PaneSide::Left);
    assert!(first != middle && middle != last);

    wire.start_find();
    wire.feed(middle);
    wire.feed(last);
    let middle_index = wire
        .ws
        .column(PaneSide::Left)
        .tabs()
        .iter()
        .position(|tab| tab.id() == middle)
        .expect("middle tab is open");

    // Close the first tab: `middle` moves one slot left, and `last` now sits
    // where `middle` used to.
    wire.run("tab.close", json!({ "tab": first.get() }));
    let tabs: Vec<TabId> = wire
        .ws
        .column(PaneSide::Left)
        .tabs()
        .iter()
        .map(|tab| tab.id())
        .collect();
    assert_eq!(
        tabs.get(middle_index).copied(),
        Some(last),
        "fixture must put a different fed tab at the addressed tab's old index"
    );
    assert_eq!(wire.active_tab(PaneSide::Left), last);

    wire.close_results(Some(middle))
        .expect("a moved, inactive tab must still be addressable");

    assert!(!wire.is_fed(middle), "the moved tab must leave results");
    assert!(
        wire.is_fed(last),
        "the tab now at the moved tab's old position must stay fed"
    );
    assert_eq!(
        wire.active_tab(PaneSide::Left),
        last,
        "closing results must not activate the addressed tab"
    );
    assert_eq!(wire.ws.active_side(), PaneSide::Left);
}

#[test]
fn a_closed_tab_is_a_typed_error_and_never_retargets_the_replacement() {
    let mut wire = Wire::new();
    let original = wire.active_tab(PaneSide::Left);
    wire.run("tab.new", Value::Null);
    wire.settle_side(PaneSide::Left);
    let replacement = wire.active_tab(PaneSide::Left);

    wire.start_find();
    wire.feed(original);
    wire.feed(replacement);
    wire.run("tab.close", json!({ "tab": original.get() }));
    assert!(
        wire.ws.find_tab(original).is_none(),
        "fixture closed the tab"
    );
    assert_eq!(wire.active_tab(PaneSide::Left), replacement);

    let err = wire
        .close_results(Some(original))
        .expect_err("closing results of a closed tab must fail");
    assert_eq!(
        err.kind,
        ApiErrorKind::UnknownTab,
        "a missing tab must be the typed missing-tab error, got {err:?}"
    );
    assert!(
        wire.is_fed(replacement),
        "a missing tab must never fall back to the active tab"
    );
}

#[test]
fn a_stale_overlay_closes_without_a_live_search() {
    let mut wire = Wire::new();
    let left = wire.active_tab(PaneSide::Left);
    wire.start_find();
    wire.feed(left);
    wire.run("find.cancel", Value::Null);
    assert!(
        wire.ws.find_session().is_none(),
        "fixture dropped the search"
    );

    // No `ListWindow` on this tab in between: that query would clear the
    // marker itself and hide what the command did.
    wire.close_results(Some(left))
        .expect("a stale overlay must close without a live search");

    // A marker left in place would revive over the next search.
    wire.start_find();
    assert!(
        !wire.is_fed(left),
        "the stale overlay marker must be gone, not revived by a new search"
    );
    assert_eq!(wire.chrome(left).listing_kind, ListingKind::Directory);
}

#[test]
fn an_unfed_live_tab_is_a_no_op() {
    let mut wire = Wire::new();
    let left = prepare_left_directory(&mut wire);
    let right = wire.active_tab(PaneSide::Right);
    wire.start_find();
    let search = wire.find_window();
    wire.feed(right);
    wire.ws.set_active_side(PaneSide::Left);
    let before = directory_state(&mut wire, left);

    wire.close_results(Some(left))
        .expect("an unfed live tab must be a successful no-op");
    wire.close_results(None)
        .expect("the unfed active tab must be a successful no-op");

    assert_eq!(directory_state(&mut wire, left), before);
    assert!(wire.is_fed(right), "the fed tab elsewhere is untouched");
    assert_eq!(wire.find_window().source_id, search.source_id);
}

#[test]
fn restored_cursor_replaces_the_hit_as_quick_view_and_file_action_target() {
    let mut wire = Wire::new();
    let tab = prepare_left_directory(&mut wire);
    let cursor_path = {
        let window = wire.window(tab);
        let index = window.cursor_index.expect("fixture placed a cursor") as usize;
        format!("{HOME}/{}", window.rows[index].name)
    };
    wire.run("view.quick_toggle", Value::Null);
    assert_eq!(
        quick_view_path(&wire).as_deref(),
        Some(cursor_path.as_str()),
        "fixture: quick view starts on the directory cursor"
    );

    wire.start_find();
    wire.feed(tab);
    // Land the find cursor on the first hit so quick view follows it.
    wire.run("cursor.first", Value::Null);
    let hit = wire.find_window().rows[0].name.clone();
    assert_eq!(
        quick_view_path(&wire).as_deref(),
        Some(hit.as_str()),
        "fixture: while fed, quick view previews the find hit"
    );

    wire.close_results(Some(tab)).expect("find.close_results");

    assert_eq!(
        quick_view_path(&wire).as_deref(),
        Some(cursor_path.as_str()),
        "quick view must follow the restored directory cursor, not the hit"
    );
    wire.run("view.open", Value::Null);
    assert_eq!(
        wire.ws
            .viewer_session()
            .map(|session| session.path().display())
            .as_deref(),
        Some(cursor_path.as_str()),
        "a cursor file action must resolve the directory entry, not the hit"
    );
}

fn quick_view_path(wire: &Wire) -> Option<String> {
    wire.ws
        .quick_view_session()
        .map(|session| session.path().display())
}
