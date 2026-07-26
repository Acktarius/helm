//! Dispatch: map helm-api's wire-level `Command`/`Query`/`Event` onto a live
//! [`Workspace`] (Task 5.2, re-founded on `Workspace` by group 7).
//!
//! # From session-level to workspace-level (group 7)
//! Through group 6, this module dispatched against a bare [`ListingSession`]
//! (one directory, addressed by path) — a deliberately different, narrower
//! shape than [`workspace::commands::build_registry`]'s `Registry<Workspace>`
//! dispatch, because `Workspace` didn't exist yet. Group 7 closes that gap:
//! `Query::ListWindow` is now addressed by opaque [`TabId`] instead of path
//! (removing the "two tabs on the same directory can't be told apart"
//! ambiguity the old module doc named), `Command::Navigate` is implemented
//! instead of returning `Unsupported`, and `Command::Execute` runs a
//! registered command through a caller-supplied `Registry<Workspace>`. Every
//! function in this module now takes a `&Workspace`/`&mut Workspace` (plus a
//! `&Registry<Workspace>` where a command needs to be looked up), not a bare
//! `ListingSession`.
//!
//! # Addressing: reads are per-tab, writes act on the active tab
//! [`Query::ListWindow`] names any open tab by its [`TabId`] — a frontend
//! renders every open tab at once, so reads need arbitrary addressing.
//! `Command::Navigate`/`SetSort`/`SetFilter`/`Execute` carry no tab/pane
//! field at all (their wire shapes are pinned by the frontend-api spec) and
//! act on the workspace's currently active pane's active tab instead — the
//! same "current context" a keybinding acts on. A frontend that wants to act
//! on a different tab switches to it first (e.g. `Execute` with
//! `"tab.next"`/`"panel.switch"`), then dispatches.
//!
//! Sort/filter wire types (`helm_api::SortKey`/`SortDirection`) are
//! deliberately distinct from the engine's own (`crate::SortKey`/
//! `SortDirection`, in [`crate::listing`]) — see their doc comments in
//! helm-api for why — so every `SetSort` dispatch (and `Query::Workspace`'s
//! per-tab sort snapshot) maps one onto the other via
//! [`to_core_sort_key`]/[`to_core_sort_direction`] and their inverses.

use helm_api::{
    ApiError, Category as ApiCategory, Command, CommandInfo, Event, HotlistEntry, PaneSide,
    PaneSnapshot, Query, QueryResult, SortDirection as ApiSortDirection, SortKey as ApiSortKey,
    TabSnapshot, WorkspaceSnapshot,
};
use helm_vfs::VPath;

use crate::command::{Category as CoreCategory, Registry};
use crate::error::{CoreError, Result};
use crate::listing::{SortDirection as CoreSortDirection, SortKey as CoreSortKey};
use crate::workspace::{PaneColumn, Tab, TaggedEvent, Workspace, WorkspaceEvent};

/// Map helm-api's wire [`ApiSortKey`] onto the engine's [`CoreSortKey`].
///
/// `pub(crate)`: `workspace::commands`' `view.sort` handler reuses this
/// exact mapping rather than defining a second one — see that module's
/// docs.
pub(crate) fn to_core_sort_key(key: ApiSortKey) -> CoreSortKey {
    match key {
        ApiSortKey::Name => CoreSortKey::Name,
        ApiSortKey::Ext => CoreSortKey::Ext,
        ApiSortKey::Size => CoreSortKey::Size,
        ApiSortKey::Mtime => CoreSortKey::Mtime,
    }
}

/// Map helm-api's wire [`ApiSortDirection`] onto the engine's
/// [`CoreSortDirection`]. `pub(crate)` — see [`to_core_sort_key`].
pub(crate) fn to_core_sort_direction(direction: ApiSortDirection) -> CoreSortDirection {
    match direction {
        ApiSortDirection::Asc => CoreSortDirection::Asc,
        ApiSortDirection::Desc => CoreSortDirection::Desc,
    }
}

/// The inverse of [`to_core_sort_key`] — used by [`tab_snapshot`] to render
/// a tab's live engine-level sort state back onto the wire for
/// `Query::Workspace`.
fn to_api_sort_key(key: CoreSortKey) -> ApiSortKey {
    match key {
        CoreSortKey::Name => ApiSortKey::Name,
        CoreSortKey::Ext => ApiSortKey::Ext,
        CoreSortKey::Size => ApiSortKey::Size,
        CoreSortKey::Mtime => ApiSortKey::Mtime,
    }
}

/// The inverse of [`to_core_sort_direction`] — see [`to_api_sort_key`].
fn to_api_sort_direction(direction: CoreSortDirection) -> ApiSortDirection {
    match direction {
        CoreSortDirection::Asc => ApiSortDirection::Asc,
        CoreSortDirection::Desc => ApiSortDirection::Desc,
    }
}

/// Map the engine's [`CoreCategory`] onto helm-api's wire [`ApiCategory`] —
/// used by [`commands_snapshot`] for `Query::Commands`.
fn to_api_category(category: CoreCategory) -> ApiCategory {
    match category {
        CoreCategory::Panel => ApiCategory::Panel,
        CoreCategory::Navigation => ApiCategory::Navigation,
        CoreCategory::Tabs => ApiCategory::Tabs,
        CoreCategory::History => ApiCategory::History,
        CoreCategory::Hotlist => ApiCategory::Hotlist,
        CoreCategory::Cursor => ApiCategory::Cursor,
        CoreCategory::Selection => ApiCategory::Selection,
        CoreCategory::Palette => ApiCategory::Palette,
    }
}

/// Drive `workspace` with an incoming [`Command`] — the wire-facing
/// boundary function: on failure, this returns [`ApiError`], not
/// [`CoreError`], so a consumer NEVER receives an opaque, unserializable
/// error (`docs/ARCHITECTURE.md` §8.5; Task 7.5). The rich [`CoreError`]
/// still exists and is still what every function this calls returns
/// internally — [`handle_command_core`] is that internal entry point, kept
/// separate so a native (non-wire) embedder within this crate could match
/// on `CoreError` directly if it ever needed to — but THIS function, the
/// one a transport actually calls, is where that conversion happens, via
/// `.map_err(ApiError::from)`.
///
/// - `Navigate` resolves `path` and navigates the workspace's active pane's
///   active tab — [`Workspace::navigate`] — instead of returning
///   `Unsupported` (Task 7.3).
/// - `SetSort`/`SetFilter` map the wire enums onto the engine's own (via
///   [`to_core_sort_key`]/[`to_core_sort_direction`]) and forward straight
///   onto the active tab, mirroring [`Workspace::set_sort`]/
///   [`Workspace::quick_filter`].
/// - `Execute` deserializes `args` against `id`'s registered argument type
///   and runs the attached handler via `registry.dispatch` — the wire entry
///   point onto [`Registry::dispatch`] (Task 7.3). An unregistered id, an
///   id with no handler attached, or arguments that don't fit all surface as
///   the same typed [`CoreError`] `Registry::dispatch` already returns,
///   converted to [`ApiError`] like every other failure here.
pub fn handle_command(
    workspace: &mut Workspace,
    registry: &Registry<Workspace>,
    cmd: Command,
) -> std::result::Result<(), ApiError> {
    handle_command_core(workspace, registry, cmd).map_err(ApiError::from)
}

/// The [`CoreError`]-returning implementation [`handle_command`] wraps —
/// see that function's doc comment for why the split exists.
fn handle_command_core(
    workspace: &mut Workspace,
    registry: &Registry<Workspace>,
    cmd: Command,
) -> Result<()> {
    match cmd {
        Command::Navigate { path } => {
            let target = VPath::parse(path.as_str())?;
            workspace.navigate(workspace.active_side(), target)
        }
        Command::SetSort { key, direction } => {
            workspace.set_sort(to_core_sort_key(key), to_core_sort_direction(direction));
            Ok(())
        }
        Command::SetFilter { pattern } => workspace.quick_filter(&pattern),
        Command::Execute { id, args } => registry.dispatch(workspace, &id, args),
    }
}

/// Answer `q` against `workspace`/`registry` — the wire-facing boundary
/// function; see [`handle_command`]'s doc comment for why this returns
/// [`ApiError`] rather than [`CoreError`] and why [`handle_query_core`]
/// exists alongside it.
///
/// - `ListWindow` looks `tab` up across both pane columns
///   ([`Workspace::find_tab`]) and answers via [`crate::workspace::Tab::query_window`],
///   which is also what decorates the window with that tab's selection and
///   cursor before it crosses the boundary. An unknown `tab` is
///   [`CoreError::UnknownTab`] — Phase 2's tab addressing replaces the
///   Phase-0-era path-mismatch check this same query used to need.
/// - `Workspace`, `Commands`, and `Hotlist` are bounded by tab count,
///   registry size, and hotlist size respectively (ADR-0002), built by
///   [`workspace_snapshot`]/[`commands_snapshot`]/[`hotlist_snapshot`].
pub fn handle_query(
    workspace: &Workspace,
    registry: &Registry<Workspace>,
    q: Query,
) -> std::result::Result<QueryResult, ApiError> {
    handle_query_core(workspace, registry, q).map_err(ApiError::from)
}

/// The [`CoreError`]-returning implementation [`handle_query`] wraps.
fn handle_query_core(
    workspace: &Workspace,
    registry: &Registry<Workspace>,
    q: Query,
) -> Result<QueryResult> {
    match q {
        Query::ListWindow { tab, offset, len } => {
            let found = workspace
                .find_tab(tab)
                .ok_or(CoreError::UnknownTab(tab.get()))?;
            Ok(QueryResult::Window(found.query_window(offset, len)))
        }
        Query::Workspace => Ok(QueryResult::Workspace(workspace_snapshot(workspace))),
        Query::Commands => Ok(QueryResult::Commands(commands_snapshot(registry))),
        Query::Hotlist => Ok(QueryResult::Hotlist(hotlist_snapshot(workspace))),
    }
}

/// Build one tab's [`TabSnapshot`] — path, live sort/filter state (mapped
/// onto the wire enums), and the active-view entry count (cheap: `total` is
/// computed by [`crate::session::ListingSession::query_window`] with `len =
/// 0`, which short-circuits before materializing any rows).
fn tab_snapshot(tab: &Tab) -> TabSnapshot {
    let (sort_key, sort_direction) = tab.session().sort();
    TabSnapshot {
        tab: tab.id(),
        path: tab.path().display().into(),
        sort_key: to_api_sort_key(sort_key),
        sort_direction: to_api_sort_direction(sort_direction),
        filter: tab.session().filter(),
        total: tab.session().query_window(0, 0).total,
    }
}

/// Build one column's [`PaneSnapshot`].
fn pane_snapshot(column: &PaneColumn) -> PaneSnapshot {
    PaneSnapshot {
        side: column.side(),
        tabs: column.tabs().iter().map(tab_snapshot).collect(),
        active_tab: column.active().id(),
    }
}

/// Build the whole [`WorkspaceSnapshot`] for `Query::Workspace` — bounded by
/// tab count (ADR-0002), never by directory size: exactly two
/// [`PaneSnapshot`]s, each with as many [`TabSnapshot`]s as that column has
/// open tabs.
fn workspace_snapshot(workspace: &Workspace) -> WorkspaceSnapshot {
    WorkspaceSnapshot {
        active_side: workspace.active_side(),
        left: pane_snapshot(workspace.column(PaneSide::Left)),
        right: pane_snapshot(workspace.column(PaneSide::Right)),
    }
}

/// Build the [`CommandInfo`] list for `Query::Commands` — bounded by
/// registry size (ADR-0002).
fn commands_snapshot(registry: &Registry<Workspace>) -> Vec<CommandInfo> {
    registry
        .enumerate()
        .into_iter()
        .map(|meta| CommandInfo {
            id: meta.id.to_string(),
            title: meta.title.to_owned(),
            category: to_api_category(meta.category),
            binding: meta.default_binding.map(str::to_owned),
            // `meta.args_schema` is already computed once at catalog
            // registration time (`CommandMeta::new`) — rendered to plain
            // JSON here, not carried as the typed `schemars::RootSchema`,
            // so `helm-api` never needs a `schemars`-schema-of-a-schema
            // derive. Serialization of a `RootSchema` cannot fail in
            // practice (it is plain derived data, no floats/non-string
            // keys), but this crate denies `unwrap`/`expect` in production
            // regardless — `Value::Null` is the harmless degenerate
            // fallback, never reached in exercised code.
            args_schema: serde_json::to_value(&meta.args_schema).unwrap_or(serde_json::Value::Null),
        })
        .collect()
}

/// Build the [`HotlistEntry`] list for `Query::Hotlist` — bounded by
/// hotlist size (ADR-0002), the same "invocable via `Command::Execute` but
/// otherwise unobservable" gap `select.toggle_size`'s directory-size fix
/// closed, applied to `hotlist.add`.
fn hotlist_snapshot(workspace: &Workspace) -> Vec<HotlistEntry> {
    workspace
        .hotlist()
        .entries()
        .iter()
        .map(|entry| HotlistEntry {
            name: entry.name.clone(),
            path: entry.path.display().into(),
        })
        .collect()
}

/// Map a pane/tab-[`TaggedEvent`] onto the wire-level [`Event`] (Task 7.6).
///
/// Every current `WorkspaceEvent` variant maps onto `Event::ListingUpdated`,
/// tagged with the same `pane`/`tab` the tab-level pump attached — this
/// includes a completed `select.toggle_size` directory-size computation,
/// which lands its result in queryable state
/// (`crate::session::DirectorySizeHandle::apply`) and then emits an
/// ordinary `ListingUpdated` on that tab's session, exactly like any other
/// listing change (no separate wire event for it — see `WorkspaceEvent`'s
/// doc comment). Returns `Option`, not `Event`, so a future `WorkspaceEvent`
/// variant with no wire representation stays a deliberate `None` here
/// rather than forcing one onto the wire.
pub fn to_api_event(tagged: TaggedEvent) -> Option<Event> {
    match tagged.event {
        WorkspaceEvent::Listing(update) => Some(Event::ListingUpdated {
            pane: tagged.side,
            tab: tagged.tab,
            generation: update.generation,
            total: update.total,
        }),
    }
}

#[cfg(test)]
mod dispatch_tests {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use helm_api::{
        ApiErrorKind, Command, PaneSide, Query, QueryResult, SortDirection as ApiSortDirection,
        SortKey as ApiSortKey, TabId,
    };
    use helm_testkit::FakeVfs;
    use helm_vfs::{MountTable, VPath};

    use super::*;
    use crate::workspace::commands::build_registry;
    use crate::workspace::Workspace;

    fn vp(s: &str) -> VPath {
        VPath::parse(s).expect("valid test path")
    }

    fn mounts(vfs: FakeVfs) -> MountTable {
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), Arc::new(vfs));
        table
    }

    fn wait_complete(session: &crate::session::ListingSession) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !session.is_complete() && Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(session.is_complete(), "enumeration never completed");
    }

    fn workspace(vfs: FakeVfs, left: &str, right: &str) -> Workspace {
        let ws = Workspace::new(mounts(vfs), vp(left), vp(right)).expect("workspace must open");
        wait_complete(ws.column(PaneSide::Left).active().session());
        wait_complete(ws.column(PaneSide::Right).active().session());
        ws
    }

    fn list_window(tab: TabId, offset: u64, len: u32) -> Query {
        Query::ListWindow { tab, offset, len }
    }

    fn expect_window(result: QueryResult) -> helm_api::WindowResult {
        match result {
            QueryResult::Window(window) => window,
            other => panic!("expected QueryResult::Window, got {other:?}"),
        }
    }

    #[test]
    fn set_sort_command_really_drives_the_active_tabs_query_order() {
        // Names are alphabetically the OPPOSITE of their size order, so
        // name-asc (the default) and size-desc produce genuinely different
        // row orders — this is what makes the test able to detect a no-op
        // dispatch instead of accidentally passing either way.
        let vfs = FakeVfs::builder()
            .dir("/docs")
            .file("/docs/aaa_smallest.txt", 5)
            .file("/docs/mmm_medium.txt", 50)
            .file("/docs/zzz_largest.txt", 500)
            .build();
        let mut ws = workspace(vfs, "/docs", "/docs");
        let registry = build_registry().expect("registry must build");
        let tab_id = ws.column(PaneSide::Left).active().id();

        let default_window = expect_window(
            handle_query(&ws, &registry, list_window(tab_id, 0, 10)).expect("query must succeed"),
        );
        let default_names: Vec<&str> = default_window
            .rows
            .iter()
            .map(|r| r.name.as_str())
            .collect();
        assert_eq!(
            default_names,
            vec!["aaa_smallest.txt", "mmm_medium.txt", "zzz_largest.txt"],
            "test fixture assumption broken: unexpected default order"
        );

        handle_command(
            &mut ws,
            &registry,
            Command::SetSort {
                key: ApiSortKey::Size,
                direction: ApiSortDirection::Desc,
            },
        )
        .expect("SetSort dispatch should succeed");

        let window = expect_window(
            handle_query(&ws, &registry, list_window(tab_id, 0, 10)).expect("query must succeed"),
        );
        let names: Vec<&str> = window.rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["zzz_largest.txt", "mmm_medium.txt", "aaa_smallest.txt"],
            "SetSort must actually re-order the active tab's live view, not no-op"
        );
        assert_eq!(window.total, 3);
    }

    #[test]
    fn set_filter_command_narrows_window_and_total() {
        let vfs = FakeVfs::builder()
            .dir("/docs")
            .file("/docs/matching.txt", 1)
            .file("/docs/skip.txt", 1)
            .build();
        let mut ws = workspace(vfs, "/docs", "/docs");
        let registry = build_registry().expect("registry must build");
        let tab_id = ws.column(PaneSide::Left).active().id();

        handle_command(
            &mut ws,
            &registry,
            Command::SetFilter {
                pattern: "match".into(),
            },
        )
        .expect("SetFilter dispatch should succeed");

        let window = expect_window(
            handle_query(&ws, &registry, list_window(tab_id, 0, 10)).expect("query must succeed"),
        );
        assert_eq!(
            window.total, 1,
            "filtered total must reflect the narrowed view"
        );
        assert_eq!(
            window.rows.into_iter().map(|r| r.name).collect::<Vec<_>>(),
            vec!["matching.txt"]
        );

        // Empty pattern clears the filter (engine semantic, documented at
        // the dispatch layer too) — the full view comes back.
        handle_command(
            &mut ws,
            &registry,
            Command::SetFilter {
                pattern: String::new(),
            },
        )
        .expect("empty SetFilter should clear, not error");
        let cleared = expect_window(
            handle_query(&ws, &registry, list_window(tab_id, 0, 10)).expect("query must succeed"),
        );
        assert_eq!(cleared.total, 2);
    }

    /// Task 7.3 / frontend-api spec: `Command::Navigate` for a valid
    /// directory changes the addressed (active) tab's directory instead of
    /// returning `Unsupported`. Asserted on the tab's resulting path AND its
    /// window contents — a handler that returned `Ok(())` without actually
    /// navigating would still pass an assertion on the return value alone.
    #[test]
    fn navigate_command_actually_navigates_the_active_tab() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .dir("/a/sub")
            .file("/a/sub/only.txt", 1)
            .build();
        let mut ws = workspace(vfs, "/a", "/a");
        let registry = build_registry().expect("registry must build");

        handle_command(
            &mut ws,
            &registry,
            Command::Navigate {
                path: "/a/sub".into(),
            },
        )
        .expect("Navigate dispatch should succeed");

        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/a/sub"));
        wait_complete(ws.column(PaneSide::Left).active().session());
        let tab_id = ws.column(PaneSide::Left).active().id();
        let window = expect_window(
            handle_query(&ws, &registry, list_window(tab_id, 0, 10)).expect("query must succeed"),
        );
        assert_eq!(
            window.rows.into_iter().map(|r| r.name).collect::<Vec<_>>(),
            vec!["only.txt"],
            "Navigate must really move the tab, not merely report success"
        );
    }

    /// The mutation-testing guard the group brief calls out by name: mutate
    /// the handler to ignore `Navigate`'s `path` (revert to `Unsupported`)
    /// and this must fail.
    #[test]
    fn navigate_command_for_an_invalid_path_is_a_typed_error() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");
        let registry = build_registry().expect("registry must build");

        let err = handle_command(
            &mut ws,
            &registry,
            Command::Navigate {
                path: "/a/does-not-exist".into(),
            },
        )
        .expect_err("navigating to a nonexistent path must fail");
        assert_eq!(err.kind, ApiErrorKind::Vfs);
    }

    /// `Command::Execute` runs a registered command through the caller's
    /// `Registry<Workspace>`, and its effect is visible through a
    /// subsequent query — the frontend-api spec's "registry commands
    /// dispatch through Execute" scenario.
    #[test]
    fn execute_command_runs_a_registered_command_visible_through_a_later_query() {
        let vfs = FakeVfs::builder().dir("/a").dir("/a/b").build();
        let mut ws = workspace(vfs, "/a/b", "/a");
        let registry = build_registry().expect("registry must build");

        handle_command(
            &mut ws,
            &registry,
            Command::Execute {
                id: "nav.parent".into(),
                args: serde_json::Value::Null,
            },
        )
        .expect("Execute dispatch should succeed");

        assert_eq!(
            ws.column(PaneSide::Left).active().path(),
            &vp("/a"),
            "Execute(nav.parent) must really move the active tab"
        );
    }

    /// Blocker (independent review): `handle_command` — the wire-facing
    /// entry point, not a hand-constructed `CoreError` — is what a real
    /// dispatch failure must surface as an actionable `ApiError`. Checks
    /// `kind`, `target`, AND `action` are all populated, per the
    /// frontend-api spec's "core error converts to a wire error" scenario.
    #[test]
    fn execute_command_with_unknown_id_yields_an_actionable_api_error() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");
        let registry = build_registry().expect("registry must build");

        let err = handle_command(
            &mut ws,
            &registry,
            Command::Execute {
                id: "nope.nope".into(),
                args: serde_json::Value::Null,
            },
        )
        .expect_err("an unregistered id must error");
        assert_eq!(err.kind, ApiErrorKind::UnknownCommand);
        assert_eq!(err.target.as_deref(), Some("nope.nope"));
        assert!(
            err.action.is_some(),
            "an unknown command id has an actionable next step (check Query::Commands)"
        );
        assert!(
            err.reason.contains("nope.nope"),
            "reason must name the offending id, got: {}",
            err.reason
        );
    }

    /// Task 7.1's core scenario: two tabs open on DIFFERENT directories,
    /// each queried by its own `TabId`, each answers with its own tab's
    /// contents — no path disambiguation, and (crucially, for a
    /// mutation-discriminating fixture) NEITHER tab's directory is a subset
    /// of the other's, so a handler that ignored `tab` and always served
    /// the active tab would return the wrong rows for the other one.
    #[test]
    fn list_window_addresses_the_named_tab_not_whichever_is_active() {
        let vfs = FakeVfs::builder()
            .dir("/left")
            .file("/left/only-in-left.txt", 1)
            .dir("/right")
            .file("/right/only-in-right.txt", 1)
            .build();
        let ws = workspace(vfs, "/left", "/right");
        let registry = build_registry().expect("registry must build");
        assert_eq!(ws.active_side(), PaneSide::Left);

        let left_tab = ws.column(PaneSide::Left).active().id();
        let right_tab = ws.column(PaneSide::Right).active().id();
        assert_ne!(left_tab, right_tab);

        let left_window = expect_window(
            handle_query(&ws, &registry, list_window(left_tab, 0, 10))
                .expect("left query must succeed"),
        );
        assert_eq!(
            left_window
                .rows
                .into_iter()
                .map(|r| r.name)
                .collect::<Vec<_>>(),
            vec!["only-in-left.txt"]
        );

        let right_window = expect_window(
            handle_query(&ws, &registry, list_window(right_tab, 0, 10))
                .expect("right query must succeed — even though it is NOT the active side"),
        );
        assert_eq!(
            right_window
                .rows
                .into_iter()
                .map(|r| r.name)
                .collect::<Vec<_>>(),
            vec!["only-in-right.txt"],
            "querying the right (inactive) tab must return ITS rows, not the active tab's"
        );
    }

    #[test]
    fn list_window_for_an_unknown_tab_is_a_typed_error() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let ws = workspace(vfs, "/a", "/a");
        let registry = build_registry().expect("registry must build");

        let bogus = TabId::new(999_999);
        let err = handle_query(&ws, &registry, list_window(bogus, 0, 10))
            .expect_err("an unknown TabId must be rejected, not silently answered");
        assert_eq!(err.kind, ApiErrorKind::UnknownTab);
        assert_eq!(err.target.as_deref(), Some("999999"));
    }

    /// `Query::ListWindow` decorates `selected`/`cursor_index` from the
    /// named tab — the frontend-api spec's "selection and cursor ride
    /// along" scenario, exercised through the dispatch surface (not
    /// directly against `Tab::query_window`) so a regression in the wiring
    /// between the two is caught here too.
    #[test]
    fn list_window_decorates_selection_and_cursor_from_the_tab() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .file("/a/aaa.txt", 1)
            .file("/a/bbb.txt", 1)
            .file("/a/ccc.txt", 1)
            .build();
        let mut ws = workspace(vfs, "/a", "/a");
        let registry = build_registry().expect("registry must build");
        let tab_id = ws.column(PaneSide::Left).active().id();

        let bbb_id = ws
            .column(PaneSide::Left)
            .active()
            .session()
            .id_at(1)
            .expect("bbb.txt at index 1");
        {
            let tab = ws.column_mut(PaneSide::Left).active_mut();
            tab.set_cursor(Some(bbb_id));
            tab.selection_mut().insert(bbb_id);
        }

        let window = expect_window(
            handle_query(&ws, &registry, list_window(tab_id, 0, 10)).expect("query must succeed"),
        );
        assert_eq!(window.cursor_index, Some(1));
        assert!(window.rows[0].name == "aaa.txt" && !window.rows[0].selected);
        assert!(
            window.rows[1].name == "bbb.txt" && window.rows[1].selected,
            "bbb.txt must report selected = true"
        );
        assert!(window.rows[2].name == "ccc.txt" && !window.rows[2].selected);
    }

    /// The mutation-testing guard named in the group brief: the cursor's
    /// entry excluded by the active filter must report `cursor_index` as
    /// absent, not clamped to some other position.
    #[test]
    fn list_window_cursor_index_is_absent_once_filtered_out() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .file("/a/keep.txt", 1)
            .file("/a/drop.txt", 1)
            .build();
        let mut ws = workspace(vfs, "/a", "/a");
        let registry = build_registry().expect("registry must build");
        let tab_id = ws.column(PaneSide::Left).active().id();

        let drop_id = ws
            .column(PaneSide::Left)
            .active()
            .session()
            .id_at(0)
            .expect("drop.txt at index 0 (name asc)");
        ws.column_mut(PaneSide::Left)
            .active_mut()
            .set_cursor(Some(drop_id));

        handle_command(
            &mut ws,
            &registry,
            Command::SetFilter {
                pattern: "keep".into(),
            },
        )
        .expect("SetFilter dispatch should succeed");

        let window = expect_window(
            handle_query(&ws, &registry, list_window(tab_id, 0, 10)).expect("query must succeed"),
        );
        assert_eq!(
            window.cursor_index, None,
            "a cursor whose entry is filtered out of the active view must report absent"
        );
    }

    #[test]
    fn query_workspace_reports_pane_and_tab_structure() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .file("/a/one.txt", 1)
            .dir("/b")
            .build();
        let mut ws = workspace(vfs, "/a", "/b");
        let registry = build_registry().expect("registry must build");

        handle_command(
            &mut ws,
            &registry,
            Command::SetFilter {
                pattern: "one".into(),
            },
        )
        .expect("SetFilter dispatch should succeed");

        let result = handle_query(&ws, &registry, Query::Workspace).expect("query must succeed");
        let snapshot = match result {
            QueryResult::Workspace(snapshot) => snapshot,
            other => panic!("expected QueryResult::Workspace, got {other:?}"),
        };
        assert_eq!(snapshot.active_side, PaneSide::Left);
        assert_eq!(snapshot.left.tabs.len(), 1);
        assert_eq!(snapshot.left.tabs[0].path.as_str(), "/a");
        assert_eq!(snapshot.left.tabs[0].filter.as_deref(), Some("one"));
        assert_eq!(snapshot.left.tabs[0].total, 1);
        assert_eq!(snapshot.left.active_tab, snapshot.left.tabs[0].tab);
        assert_eq!(snapshot.right.tabs.len(), 1);
        assert_eq!(snapshot.right.tabs[0].path.as_str(), "/b");
        assert_eq!(snapshot.right.tabs[0].filter, None);
    }

    /// Finding 7: `hotlist.add` is dispatchable from the wire via
    /// `Command::Execute`, and its result must be observable through a
    /// query — the same defect class `select.toggle_size` had. Round-trips
    /// through the real dispatch surface: `Execute("hotlist.add")` then
    /// `Query::Hotlist` must show the entry it just added.
    #[test]
    fn query_hotlist_reports_an_entry_added_through_execute() {
        let vfs = FakeVfs::builder().dir("/a").dir("/a/b").build();
        let mut ws = workspace(vfs, "/a/b", "/a");
        let registry = build_registry().expect("registry must build");

        handle_command(
            &mut ws,
            &registry,
            Command::Execute {
                id: "hotlist.add".into(),
                args: serde_json::Value::Null,
            },
        )
        .expect("Execute(hotlist.add) should succeed");

        let result = handle_query(&ws, &registry, Query::Hotlist).expect("query must succeed");
        let entries = match result {
            QueryResult::Hotlist(entries) => entries,
            other => panic!("expected QueryResult::Hotlist, got {other:?}"),
        };
        assert_eq!(
            entries.len(),
            1,
            "the entry added via Execute must be visible through Query::Hotlist"
        );
        assert_eq!(entries[0].name, "b");
        assert_eq!(entries[0].path.as_str(), "/a/b");
    }

    #[test]
    fn query_commands_enumerates_the_registry_with_bindings() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let ws = workspace(vfs, "/a", "/a");
        let registry = build_registry().expect("registry must build");

        let result = handle_query(&ws, &registry, Query::Commands).expect("query must succeed");
        let commands = match result {
            QueryResult::Commands(commands) => commands,
            other => panic!("expected QueryResult::Commands, got {other:?}"),
        };
        assert_eq!(
            commands.len(),
            registry.enumerate().len(),
            "Query::Commands must enumerate the whole registry"
        );
        let nav_parent = commands
            .iter()
            .find(|c| c.id == "nav.parent")
            .expect("nav.parent must be present");
        assert_eq!(nav_parent.binding.as_deref(), Some("Backspace"));
        assert_eq!(nav_parent.category, helm_api::Category::Navigation);

        // Finding 6: a generic palette needs to discover a command's
        // argument shape, not just its id/title — `hotlist.go` takes a
        // required `name` string, which must show up in its args_schema.
        let hotlist_go = commands
            .iter()
            .find(|c| c.id == "hotlist.go")
            .expect("hotlist.go must be present");
        assert_eq!(
            hotlist_go.args_schema.pointer("/required/0"),
            Some(&serde_json::json!("name")),
            "hotlist.go's args_schema must name its required `name` argument, got: {:?}",
            hotlist_go.args_schema
        );

        // A no-argument command's schema must be present too (not merely
        // absent/null-shaped by omission) — `nav.parent` takes `NoArgs`.
        assert!(
            !nav_parent.args_schema.is_null(),
            "even a no-argument command must carry a real (non-null) schema document"
        );
    }

    #[test]
    fn to_api_event_tags_a_listing_update_with_its_pane_and_tab() {
        use crate::session::ListingUpdated;
        use crate::workspace::WorkspaceEvent;

        let tagged = TaggedEvent {
            side: PaneSide::Right,
            tab: TabId::new(9),
            event: WorkspaceEvent::Listing(ListingUpdated {
                generation: 4,
                total: 2,
            }),
        };
        let event = to_api_event(tagged).expect("a Listing event must map to Some(Event)");
        assert_eq!(
            event,
            Event::ListingUpdated {
                pane: PaneSide::Right,
                tab: TabId::new(9),
                generation: 4,
                total: 2,
            }
        );
    }

    /// Task 7.8 / ADR-0004: a consumer that MISSES an event still recovers
    /// current state by re-querying the affected tab — no state is
    /// reachable only through the event stream.
    ///
    /// Independent-review fix-round finding: the previous version of this
    /// test never touched `ws.events()` at all, making it indistinguishable
    /// from (and a near-duplicate of)
    /// `set_filter_command_narrows_window_and_total` — it would pass
    /// identically even if the event bus were entirely broken, since
    /// nothing here checked that an event existed to be missed. Fixed by
    /// EXPLICITLY draining the real event first (`std::sync::mpsc::Receiver`
    /// has no non-consuming peek, so "received but discarded" is the
    /// closest a single-subscriber channel can model "missed" — the
    /// property under test, that recovery does not depend on the event's
    /// payload, holds either way) and asserting on data the event
    /// STRUCTURALLY cannot carry: `Event::ListingUpdated` is
    /// `generation`/`total` only, per its own doc comment, never row
    /// names — so `keep.txt` showing up after re-querying is proof the
    /// state came from the query, not from anything smuggled through the
    /// discarded event.
    #[test]
    fn a_consumer_that_misses_an_event_recovers_current_state_by_requerying() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .file("/a/keep.txt", 1)
            .file("/a/skip.txt", 1)
            .build();
        let mut ws = workspace(vfs, "/a", "/a");
        let registry = build_registry().expect("registry must build");
        let tab_id = ws.column(PaneSide::Left).active().id();

        handle_command(
            &mut ws,
            &registry,
            Command::SetFilter {
                pattern: "keep".into(),
            },
        )
        .expect("SetFilter dispatch should succeed");

        // Prove an event genuinely fired for THIS change (not a vacuous
        // "never checked" test) — tagged to the right tab — then discard
        // it without reading anything from it into the recovery assertions
        // below, simulating a consumer that missed its content.
        let dropped_event = ws
            .events()
            .recv_timeout(Duration::from_secs(5))
            .expect("SetFilter must produce a real event, or there is nothing to miss");
        assert_eq!(
            dropped_event.tab, tab_id,
            "the event that gets dropped must be the one this test's recovery checks"
        );
        let _ = dropped_event; // deliberately unused from here on

        // Recovery: re-querying the SAME tab must reflect the change
        // anyway — including row NAMES, which `Event::ListingUpdated`
        // cannot carry at all (generation/total only), so this could not
        // have been satisfied by anything leaking from the dropped event.
        let window = expect_window(
            handle_query(&ws, &registry, list_window(tab_id, 0, 10)).expect("query must succeed"),
        );
        assert_eq!(
            window.total, 1,
            "state must be recoverable by re-querying even though the event was discarded"
        );
        assert_eq!(
            window.rows.into_iter().map(|r| r.name).collect::<Vec<_>>(),
            vec!["keep.txt"],
            "row names specifically — data the dropped event never carried in the first place"
        );
    }
}
