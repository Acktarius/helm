//! `impl Workspace`: tab lifecycle (Task 5.6) — new tab, close tab, and
//! switch within a column or activate an opaque tab id across columns.

use crate::command::PaneSide;
use crate::error::Result;

use super::tab::{Tab, TabId};
use super::{open_session, Workspace};

impl Workspace {
    /// `tab.new`: open a new tab in `side`'s column at its active tab's
    /// current path, and make the new tab active (workspace-session spec:
    /// "opening a new tab duplicates the active tab's path" and "becomes
    /// active").
    ///
    /// A genuinely independent session — not a shared handle — so the new
    /// tab enumerates on its own and gets its own fresh `EntryId` space,
    /// cursor, and selection (both start empty, same as any freshly opened
    /// tab).
    pub fn new_tab(&mut self, side: PaneSide) -> Result<()> {
        let route = self.column(side).active().route();
        if !matches!(route, helm_api::PaneRoute::File { .. }) {
            let id = self.alloc_tab_id();
            let mut tab = Tab::catalogue(id, route)?;
            tab.clear_network_origin();
            self.column_mut(side).push_tab(tab);
            self.mark_session_dirty();
            self.note_project_places(side);
            return Ok(());
        }
        let path = self.column(side).active().file()?.path().clone();
        let locations = self.cached_drive_locations();
        let session = open_session(&self.mounts, &path, &self.clock, &locations)?;
        // workspace-session spec, Task 5.4 (show_hidden) + Task 6.3 (sort
        // key/direction): a tab being CREATED (this is `tab.new`'s entry
        // point) adopts the configured `[panel]` defaults — unlike a tab
        // being RESTORED (`Workspace::open_from_session`'s
        // `open_restored_tab` closure in `session_persist.rs`, which never
        // touches this and so always starts a fresh session at the table's
        // own defaults), so restoring a session never silently rewrites the
        // view the user left. No settings store attached is a silent no-op
        // — the session already starts at those same defaults, so there is
        // nothing to apply.
        //
        // `.ok()` deliberately collapses a corrupt/unreadable settings file
        // into "use the default", with no error recorded here. That is not a
        // swallowed failure: `Query::Settings` loads the SAME store and
        // propagates the load error as a typed one, so a user whose settings
        // file is corrupt is told so by the surface that exists to read
        // settings. Opening a tab is not that surface, and it has no error
        // channel of its own to add one to — `tab.new` returning an error
        // because a preference could not be read would make a corrupt
        // preferences file stop the user working, which is precisely what
        // the soft-fail pattern exists to avoid.
        let configured_settings = self.settings_store().and_then(|store| store.load().ok());
        if let Some(settings) = &configured_settings {
            super::apply_configured_panel_defaults(&session, settings);
        }
        let id = self.alloc_tab_id();
        self.bus.spawn_pump(side, id, session.events());
        let has_parent = super::navigation::parent_target_of(&self.mounts, &path).is_some();
        let mut tab = Tab::new(id, path, session);
        tab.set_has_parent(has_parent);
        if let helm_api::PaneRoute::File { remote, .. } = route {
            tab.set_remote_identity(remote);
        }
        self.column_mut(side).push_tab(tab);
        self.mark_session_dirty();
        self.note_project_places(side);
        Ok(())
    }

    /// `tab.close`: close the tab at `index` in `side`'s column.
    ///
    /// # Errors
    /// [`crate::CoreError::LastTabInColumn`] if `index` names the column's
    /// only tab — refused outright, the tab remains exactly as it was. See
    /// [`super::pane::PaneColumn::close_tab`] for the full contract
    /// (including index-range checking and active-index adjustment).
    pub fn close_tab(&mut self, side: PaneSide, index: usize) -> Result<()> {
        self.record_successful_folder_visits();
        self.poll_favorite_health();
        // Read the id BEFORE the close, and forget the tab's per-tab state
        // only AFTER it succeeded — a refused close must leave everything
        // exactly as it was.
        let closing = self.column(side).tabs().get(index).map(|tab| tab.id());
        if let Some(tab) = closing.filter(|_| self.column(side).tabs().len() > 1) {
            self.before_favorite_health_route_change(tab);
        }
        self.column_mut(side).close_tab(index)?;
        if let Some(id) = closing {
            self.forget_tab_state(id);
        }
        self.mark_session_dirty();
        self.note_project_places(side);
        Ok(())
    }

    /// Drop whatever workspace-level state was keyed to a tab that no longer
    /// exists.
    ///
    /// [`super::TabId`]s are never reused, so anything left keyed to a closed
    /// tab is unreachable forever — it would just sit in its map for the
    /// workspace's lifetime. Today that is the previous-copy selection
    /// snapshot (`workspace::reconcile`), whose own doc comment promises "at
    /// most one entry per tab"; this is what makes that true.
    ///
    /// The pending cursor landing (`workspace::reconcile`) goes with it for
    /// exactly the same reason.
    ///
    /// Outstanding operation captures are deliberately NOT dropped here: they
    /// are already bounded (`MAX_CAPTURED_OPERATIONS`), and one whose tab is
    /// gone reports [`super::ReconciliationOutcome::TabGone`] on the next
    /// reconciliation and is dropped there — which is a report a caller can
    /// see, rather than a silent disappearance.
    fn forget_tab_state(&mut self, id: super::TabId) {
        self.previous_selections.remove(&id);
        self.pending_cursor_continuity.remove(&id);
        self.last_reconciliations.remove(&id);
        self.live_retry_notice.remove(&id);
    }

    /// `tab.close` as the registry handler actually invokes it: the active
    /// side's active tab.
    pub fn close_active_tab(&mut self) -> Result<()> {
        let side = self.active_side();
        let index = self.column(side).active_index();
        self.close_tab(side, index)
    }

    /// `tab.activate`: activate the tab carrying `id` and make its owning
    /// pane active. The id is located across both columns before anything is
    /// mutated, so an unknown id leaves the workspace unchanged.
    pub fn activate_tab_by_id(&mut self, id: TabId) -> Result<()> {
        let target = [PaneSide::Left, PaneSide::Right]
            .into_iter()
            .find_map(|side| {
                self.column(side)
                    .tabs()
                    .iter()
                    .position(|tab| tab.id() == id)
                    .map(|index| (side, index))
            })
            .ok_or(crate::error::CoreError::UnknownTab(id.get()))?;

        let (side, index) = target;
        if self.column(side).active_index() != index {
            self.column_mut(side).set_active(index)?;
            self.mark_session_dirty();
            self.note_project_places(side);
        }
        self.set_active_side(side);
        Ok(())
    }

    /// `tab.close` with an explicit target: the tab carrying `id`, in
    /// whichever column holds it. This is the tabstrip ✕ path — a frontend
    /// names the tab it rendered without having to activate it (or even its
    /// pane) first.
    ///
    /// # Errors
    /// [`crate::CoreError::UnknownTab`] if no open tab carries `id`;
    /// [`crate::CoreError::LastTabInColumn`] if it is its column's only tab.
    pub fn close_tab_by_id(&mut self, id: TabId) -> Result<()> {
        for side in [PaneSide::Left, PaneSide::Right] {
            let index = self
                .column(side)
                .tabs()
                .iter()
                .position(|tab| tab.id() == id);
            if let Some(index) = index {
                return self.close_tab(side, index);
            }
        }
        Err(crate::error::CoreError::UnknownTab(id.get()))
    }

    /// `tab.close_others`: close every tab in the active side's column
    /// except the active one. Infallible at the column level (the active tab
    /// is kept, so the never-empty invariant holds), and a no-op on a
    /// single-tab column.
    pub fn close_other_tabs(&mut self) -> Result<()> {
        let side = self.active_side();
        // Same bookkeeping as [`Self::close_tab`], which this deliberately
        // does not route through (the column closes them as a batch).
        let kept = self.column(side).active().id();
        let closing: Vec<_> = self
            .column(side)
            .tabs()
            .iter()
            .map(|tab| tab.id())
            .filter(|id| *id != kept)
            .collect();
        self.column_mut(side).close_others();
        for id in closing {
            self.forget_tab_state(id);
        }
        self.mark_session_dirty();
        Ok(())
    }

    /// Switch `side`'s active tab to `index`.
    pub fn set_active_tab(&mut self, side: PaneSide, index: usize) -> Result<()> {
        self.column_mut(side).set_active(index)?;
        self.mark_session_dirty();
        self.note_project_places(side);
        Ok(())
    }

    /// `tab.next`: activate the tab after the current one in `side`'s
    /// column, wrapping from the last tab back to the first — Total
    /// Commander's `Ctrl+Tab` behavior. A no-op (stays on the same, only
    /// tab) when the column has just one tab.
    pub fn next_tab(&mut self, side: PaneSide) -> Result<()> {
        let next = {
            let column = self.column_mut(side);
            let len = column.tabs().len();
            (column.active_index() + 1) % len
        };
        self.column_mut(side).set_active(next)?;
        self.mark_session_dirty();
        self.note_project_places(side);
        Ok(())
    }

    /// `tab.prev`: the mirror of [`Self::next_tab`] — wraps from the first
    /// tab back to the last (`Ctrl+Shift+Tab`).
    pub fn prev_tab(&mut self, side: PaneSide) -> Result<()> {
        let prev = {
            let column = self.column_mut(side);
            let len = column.tabs().len();
            (column.active_index() + len - 1) % len
        };
        self.column_mut(side).set_active(prev)?;
        self.mark_session_dirty();
        self.note_project_places(side);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listing::{SortDirection, SortKey};
    use helm_testkit::FakeVfs;
    use helm_vfs::{MountTable, VPath};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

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
        wait_complete(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        wait_complete(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        ws
    }

    /// workspace-session spec scenario: a new tab in a column whose active
    /// tab is `/a` is at `/a` and becomes active.
    #[test]
    fn new_tab_duplicates_the_active_tabs_path_and_becomes_active() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");

        ws.new_tab(PaneSide::Left).expect("new tab must succeed");

        let column = ws.column(PaneSide::Left);
        assert_eq!(column.tabs().len(), 2);
        assert_eq!(column.active_index(), 1);
        assert_eq!(
            column.active().file().expect("file fixture").path(),
            &vp("/a")
        );
    }

    /// Task 4.2: `tab.new` must thread the workspace's cached `Location`
    /// registry into classification, not silently open every new tab under
    /// the local budget. Proven end-to-end through the real `tab.new`
    /// command (4.1 already covers the classifier directly): a clock past
    /// the local stall threshold but short of the network one must stall
    /// the plain local-path tab while leaving `new_tab`'s duplicate on the
    /// cached-Network-Location path un-stalled. If the plumbing dropped the
    /// locations (e.g. passed `&[]` instead of
    /// `self.cached_drive_locations()`), the new tab would wrongly apply
    /// the local threshold and both sides would stall together.
    #[test]
    fn new_tab_on_a_cached_network_location_path_applies_the_network_stall_threshold() {
        use crate::clock::test_support::LocalTestClock;
        use crate::clock::Clock;
        use helm_platform::drives::{
            DriveAccess, DriveCache, DriveEntry, DriveProbe, DriveSnapshot, VolumeKind,
        };
        use helm_testkit::{FaultRule, OpKind};
        use std::path::PathBuf;

        // The injected clock never advances during a `wait_for` spin — only
        // real wall time does — so the negative assertion below (the
        // Network session must NOT reach `Stalled`) always burns the full
        // timeout with no chance of a false pass from waiting longer:
        // 500 ms proves exactly what 5 s would. Every OTHER wait here
        // (gate entry, the positive local-stall check) resolves within a
        // few milliseconds — `session.rs`'s `IDLE_POLL_TICK` is 5 ms — so
        // 500 ms stays generous headroom for those, not a tight budget.
        const POLL_TIMEOUT: Duration = Duration::from_millis(500);
        // Only a bound on a worker thread starting; generous for loaded hosts.
        const ENTER_TIMEOUT: Duration = Duration::from_secs(5);

        fn wait_for(mut predicate: impl FnMut() -> bool, timeout: Duration) -> bool {
            let deadline = Instant::now() + timeout;
            loop {
                if predicate() {
                    return true;
                }
                if Instant::now() >= deadline {
                    return false;
                }
                std::thread::yield_now();
                std::thread::sleep(Duration::from_millis(1));
            }
        }

        struct FixedProbe(DriveSnapshot);
        impl DriveProbe for FixedProbe {
            fn probe(&self) -> DriveSnapshot {
                self.0.clone()
            }
        }

        // Two INDEPENDENT `FakeVfs` instances, each mounted directly at its
        // target path, not one shared instance: `FakeVfs::check` holds its
        // fault-schedule mutex across `HangGate::await_release` (see
        // `FaultRule::hang`'s doc comment), so a permanently-hung call on a
        // shared instance would block every other call into it too —
        // including the metadata pre-check `new_tab`'s own open needs.
        let vfs_net = FakeVfs::builder().build();
        // The left pane's initial open at `/mnt/nas` (call 1) passes through
        // untouched — it's `new_tab`'s duplicate (call 2) that must hang, so
        // the session under test never reaches Complete before the clock is
        // driven past the local threshold.
        let (net_rule, net_gate) = FaultRule::hang(OpKind::List);
        vfs_net.schedule(net_rule.on_path(&VPath::root()).after_calls(1));

        let vfs_local = FakeVfs::builder().build();
        // The right pane's plain local-path session hangs from its one and
        // only open — the sanity comparison that proves the polling
        // mechanism itself works within this test's real-time budget.
        let (local_rule, local_gate) = FaultRule::hang(OpKind::List);
        vfs_local.schedule(local_rule.on_path(&VPath::root()));

        let mut table = MountTable::new();
        table.mount(vp("/mnt/nas"), Arc::new(vfs_net));
        table.mount(vp("/local"), Arc::new(vfs_local));

        let drives = DriveCache::new(Box::new(FixedProbe(DriveSnapshot {
            entries: vec![DriveEntry {
                root: PathBuf::from("/mnt/nas"),
                label: "nas".to_owned(),
                kind: VolumeKind::Network,
                media: helm_platform::drives::MediaKind::Unknown,
                access: DriveAccess::Reachable,
                total_bytes: None,
                available_bytes: None,
                smb_identity: None,
            }],
            errors: Vec::new(),
        })));

        let clock = LocalTestClock::new();
        let mut ws = Workspace::new_with_clock_and_drives(
            table,
            vp("/mnt/nas"),
            vp("/local"),
            Arc::new(clock.clone()) as Arc<dyn Clock>,
            drives,
        )
        .expect("workspace must open");
        wait_complete(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        // Warm the drive cache so `cached_drive_locations` sees the Network
        // entry (classification only ever reads this cache, never probes).
        ws.list_locations(false);

        ws.new_tab(PaneSide::Left).expect("new tab must succeed");

        assert!(
            net_gate.wait_until_entered(ENTER_TIMEOUT),
            "new_tab's duplicate session on the Network Location path must enter list()"
        );
        assert!(
            local_gate.wait_until_entered(ENTER_TIMEOUT),
            "the right pane's plain local-path session must enter list()"
        );

        let budgets = crate::ListingBudgets::default();
        // Past the local stall threshold, short of the network one.
        clock.advance(budgets.local.stall_after + Duration::from_millis(1));

        assert!(
            wait_for(
                || ws
                    .column(PaneSide::Right)
                    .active()
                    .file()
                    .expect("file fixture")
                    .session()
                    .enumeration_phase()
                    == crate::EnumerationPhase::Stalled,
                POLL_TIMEOUT,
            ),
            "sanity: the plain local-path session must stall at the local threshold"
        );
        assert!(
            !wait_for(
                || ws
                    .column(PaneSide::Left)
                    .tab(1)
                    .expect("tab 1")
                    .file().expect("file fixture").session()
                    .enumeration_phase()
                    == crate::EnumerationPhase::Stalled,
                POLL_TIMEOUT,
            ),
            "new_tab's session on a cached Network Location path must not stall at the local threshold"
        );

        net_gate.release();
        local_gate.release();
    }

    #[test]
    fn new_tab_opens_an_independent_session_not_a_shared_one() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.new_tab(PaneSide::Left).expect("new tab must succeed");
        wait_complete(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        let old_tab_id = ws.column(PaneSide::Left).tab(0).expect("tab 0").id();
        let new_tab_id = ws.column(PaneSide::Left).tab(1).expect("tab 1").id();
        assert_ne!(
            old_tab_id, new_tab_id,
            "the new tab must have its own identity"
        );

        // Filtering the new (active) tab must not affect the old one — proof
        // the sessions are independent, not shared handles.
        ws.quick_filter("nothing-matches").expect("quick filter");
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session()
                .query_window(0, 10)
                .total,
            0
        );
        assert_eq!(
            ws.column(PaneSide::Left)
                .tab(0)
                .expect("tab 0")
                .file()
                .expect("file fixture")
                .session()
                .filter(),
            None,
            "the original tab's filter must be untouched"
        );
    }

    /// workspace-session spec, Task 5.4: a NEW tab honours the configured
    /// `[panel] show_hidden` default — the seam this task closes is
    /// `Workspace::new_tab`, which is what `tab.new` dispatches to. The
    /// tab that already existed before the settings store was attached
    /// must stay untouched, proving this is applied at creation time, not
    /// retroactively to every tab a workspace happens to hold.
    #[test]
    fn new_tab_honours_the_configured_show_hidden_default() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .file("/a/visible.txt", 1)
            .hidden_file("/a/.secret", 1)
            .build();
        let mut ws = workspace(vfs, "/a", "/a");
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session()
                .query_window(0, 10)
                .total,
            1,
            "the pre-existing tab must default to hidden-excluded"
        );

        let dir = tempfile::tempdir().expect("tempdir");
        let store = crate::SettingsStore::at(dir.path().join("settings.toml"));
        let settings = crate::Settings {
            panel: crate::PanelSettings {
                show_hidden: true,
                ..Default::default()
            },
            ..Default::default()
        };
        store.save(&settings).expect("seed settings");
        ws.set_settings_store(store);

        ws.new_tab(PaneSide::Left).expect("new tab must succeed");
        wait_complete(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        assert!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session()
                .show_hidden(),
            "a newly created tab must adopt the configured show_hidden default"
        );
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session()
                .query_window(0, 10)
                .total,
            2
        );

        assert!(
            !ws.column(PaneSide::Left)
                .tab(0)
                .expect("tab 0")
                .file()
                .expect("file fixture")
                .session()
                .show_hidden(),
            "the pre-existing tab must not be retroactively rewritten"
        );
    }

    /// workspace-session spec, Task 6.3: a NEW tab honours the configured
    /// `[panel] sort_key`/`sort_direction` default — mirrors the
    /// `show_hidden` guard above. Fixture: three files whose Name/Asc order
    /// (`a-small.txt`, `b-large.txt`, `c-mid.txt`) differs from their
    /// Size/Desc order (`b-large.txt`, `c-mid.txt`, `a-small.txt`), so
    /// asserting the actual listing order — not just the `sort()` accessor
    /// — proves the configured key/direction actually won, and the
    /// pre-existing tab (built before the store was attached) must stay at
    /// the table's own Name/Asc default, proving this applies at creation
    /// time, not retroactively.
    #[test]
    fn new_tab_honours_the_configured_sort_default_and_direction() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .file("/a/a-small.txt", 1)
            .file("/a/b-large.txt", 300)
            .file("/a/c-mid.txt", 50)
            .build();
        let mut ws = workspace(vfs, "/a", "/a");
        wait_complete(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        let pre_existing_names = |ws: &Workspace| -> Vec<String> {
            ws.column(PaneSide::Left)
                .tab(0)
                .expect("tab 0")
                .file()
                .expect("file fixture")
                .session()
                .query_window(0, 10)
                .rows
                .into_iter()
                .map(|row| row.name)
                .collect()
        };
        assert_eq!(
            pre_existing_names(&ws),
            vec!["a-small.txt", "b-large.txt", "c-mid.txt"],
            "the pre-existing tab must default to Name/Asc"
        );

        let dir = tempfile::tempdir().expect("tempdir");
        let store = crate::SettingsStore::at(dir.path().join("settings.toml"));
        let settings = crate::Settings {
            panel: crate::PanelSettings {
                sort_key: helm_api::SortKey::Size,
                sort_direction: helm_api::SortDirection::Desc,
                ..Default::default()
            },
            ..Default::default()
        };
        store.save(&settings).expect("seed settings");
        ws.set_settings_store(store);

        ws.new_tab(PaneSide::Left).expect("new tab must succeed");
        wait_complete(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );

        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session()
                .sort(),
            (SortKey::Size, SortDirection::Desc),
            "a newly created tab must adopt the configured sort default"
        );
        let new_tab_names: Vec<String> = ws
            .column(PaneSide::Left)
            .active()
            .file()
            .expect("file fixture")
            .session()
            .query_window(0, 10)
            .rows
            .into_iter()
            .map(|row| row.name)
            .collect();
        assert_eq!(
            new_tab_names,
            vec!["b-large.txt", "c-mid.txt", "a-small.txt"],
            "the new tab's listing must actually reflect Size/Desc order"
        );

        assert_eq!(
            pre_existing_names(&ws),
            vec!["a-small.txt", "b-large.txt", "c-mid.txt"],
            "the pre-existing tab must not be retroactively re-sorted"
        );
    }

    /// The regression guard: closing the only tab in a column, through the
    /// workspace's own `close_active_tab` entry point, must be refused and
    /// the tab must remain.
    #[test]
    fn closing_the_last_tab_in_a_column_is_refused_and_the_tab_remains() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");

        let err = ws
            .close_active_tab()
            .expect_err("must refuse to empty the column");
        assert!(matches!(
            err,
            crate::error::CoreError::LastTabInColumn { side: "left" }
        ));
        assert_eq!(ws.column(PaneSide::Left).tabs().len(), 1);
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .path(),
            &vp("/a")
        );
    }

    #[test]
    fn closing_a_non_active_tab_leaves_the_active_tab_in_place() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.new_tab(PaneSide::Left).expect("new tab"); // tabs: [0]=/a, [1]=/a active
        ws.set_active_tab(PaneSide::Left, 1).expect("set active");

        ws.close_tab(PaneSide::Left, 0).expect("close tab 0");
        assert_eq!(ws.column(PaneSide::Left).tabs().len(), 1);
    }

    /// The tabstrip-✕ path: closing a tab by its opaque id, without
    /// activating it — or its pane — first.
    #[test]
    fn close_tab_by_id_closes_the_named_tab_in_whichever_column_holds_it() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.new_tab(PaneSide::Right).expect("new right tab");
        let right_background = ws.column(PaneSide::Right).tab(0).expect("tab 0").id();
        let left_only = ws.column(PaneSide::Left).active().id();

        // The workspace's active side is left; the named tab sits in the
        // right column and is not even active there.
        ws.close_tab_by_id(right_background)
            .expect("closing a background right tab by id must succeed");
        assert_eq!(ws.column(PaneSide::Right).tabs().len(), 1);
        assert_eq!(ws.active_side(), PaneSide::Left);

        let err = ws
            .close_tab_by_id(left_only)
            .expect_err("the left column's only tab must be refused");
        assert!(matches!(
            err,
            crate::error::CoreError::LastTabInColumn { side: "left" }
        ));

        let err = ws
            .close_tab_by_id(TabId::new(999))
            .expect_err("an id no tab carries must be refused");
        assert!(matches!(err, crate::error::CoreError::UnknownTab(999)));
    }

    #[test]
    fn close_other_tabs_keeps_only_the_active_tab_of_the_active_side() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.new_tab(PaneSide::Left).expect("left tab 1");
        ws.new_tab(PaneSide::Left).expect("left tab 2"); // active: 2
        ws.new_tab(PaneSide::Right).expect("right tab 1");
        let kept = ws.column(PaneSide::Left).active().id();

        ws.close_other_tabs().expect("close others must succeed");

        assert_eq!(ws.column(PaneSide::Left).tabs().len(), 1);
        assert_eq!(ws.column(PaneSide::Left).active().id(), kept);
        assert_eq!(
            ws.column(PaneSide::Right).tabs().len(),
            2,
            "the inactive side's column must be untouched"
        );
    }

    #[test]
    fn set_active_tab_switches_and_out_of_range_is_a_typed_error() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.new_tab(PaneSide::Left).expect("new tab");
        ws.set_active_tab(PaneSide::Left, 0)
            .expect("switch to tab 0");
        assert_eq!(ws.column(PaneSide::Left).active_index(), 0);

        let err = ws
            .set_active_tab(PaneSide::Left, 99)
            .expect_err("index 99 must be rejected");
        assert!(matches!(
            err,
            crate::error::CoreError::TabIndexOutOfRange {
                side: "left",
                index: 99,
                ..
            }
        ));
    }

    #[test]
    fn next_tab_advances_and_wraps_from_the_last_tab_to_the_first() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.new_tab(PaneSide::Left).expect("tab 1"); // active: 1
        ws.new_tab(PaneSide::Left).expect("tab 2"); // active: 2
        ws.set_active_tab(PaneSide::Left, 0).expect("back to tab 0");

        ws.next_tab(PaneSide::Left).expect("next tab");
        assert_eq!(ws.column(PaneSide::Left).active_index(), 1);
        ws.next_tab(PaneSide::Left).expect("next tab");
        assert_eq!(ws.column(PaneSide::Left).active_index(), 2);
        ws.next_tab(PaneSide::Left).expect("next tab wraps");
        assert_eq!(
            ws.column(PaneSide::Left).active_index(),
            0,
            "next past the last tab must wrap to the first"
        );
    }

    #[test]
    fn prev_tab_retreats_and_wraps_from_the_first_tab_to_the_last() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.new_tab(PaneSide::Left).expect("tab 1");
        ws.new_tab(PaneSide::Left).expect("tab 2");
        ws.set_active_tab(PaneSide::Left, 0).expect("back to tab 0");

        ws.prev_tab(PaneSide::Left).expect("prev tab wraps");
        assert_eq!(
            ws.column(PaneSide::Left).active_index(),
            2,
            "prev before the first tab must wrap to the last"
        );
        ws.prev_tab(PaneSide::Left).expect("prev tab");
        assert_eq!(ws.column(PaneSide::Left).active_index(), 1);
    }

    #[test]
    fn next_and_prev_tab_on_a_single_tab_column_are_no_ops() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.next_tab(PaneSide::Left).expect("next on a single tab");
        assert_eq!(ws.column(PaneSide::Left).active_index(), 0);
        ws.prev_tab(PaneSide::Left).expect("prev on a single tab");
        assert_eq!(ws.column(PaneSide::Left).active_index(), 0);
    }

    /// Changing the left column's active tab via `next_tab` must not
    /// disturb the right column at all.
    #[test]
    fn next_tab_on_one_column_leaves_the_other_column_untouched() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.new_tab(PaneSide::Right).expect("right tab 1");
        ws.set_active_tab(PaneSide::Right, 0)
            .expect("back to right tab 0");

        ws.next_tab(PaneSide::Left).expect("next on the left");

        assert_eq!(ws.column(PaneSide::Right).active_index(), 0);
    }

    #[test]
    fn tab_activate_by_id_handles_same_and_inactive_panes_idempotently_and_atomically() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .file("/a/first.txt", 1)
            .file("/a/second.txt", 2)
            .build();
        let mut ws = workspace(vfs, "/a", "/a");

        // Give the original left tab state that differs from a fresh tab.
        ws.cursor_to(1).expect("place left cursor");
        ws.toggle_selection().expect("select left cursor");
        ws.new_tab(PaneSide::Left).expect("new left tab");
        wait_complete(
            ws.column(PaneSide::Left)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        ws.cursor_to(0).expect("place other left cursor");

        // Give both right tabs distinguishable cursor/selection state too.
        ws.new_tab(PaneSide::Right).expect("new right tab");
        wait_complete(
            ws.column(PaneSide::Right)
                .active()
                .file()
                .expect("file fixture")
                .session(),
        );
        ws.set_active_side(PaneSide::Right);
        ws.cursor_to(1).expect("place right foreground cursor");
        ws.toggle_selection()
            .expect("select right foreground cursor");
        ws.set_active_tab(PaneSide::Right, 0)
            .expect("right background");
        ws.cursor_to(0).expect("place right background cursor");
        ws.set_active_side(PaneSide::Left);

        let tab_state = |ws: &Workspace| {
            [PaneSide::Left, PaneSide::Right].map(|side| {
                ws.column(side)
                    .tabs()
                    .iter()
                    .map(|tab| {
                        (
                            tab.id(),
                            tab.file().expect("file fixture").path().clone(),
                            tab.file().expect("file fixture").cursor(),
                            tab.file().expect("file fixture").selection().clone(),
                        )
                    })
                    .collect::<Vec<_>>()
            })
        };

        // Same-pane background activation changes only that column's index.
        let left_target = ws.column(PaneSide::Left).tab(0).expect("left tab 0").id();
        let right_index_before = ws.column(PaneSide::Right).active_index();
        let state_before = tab_state(&ws);
        ws.activate_tab_by_id(left_target)
            .expect("same-pane activation must succeed");
        assert_eq!(ws.active_side(), PaneSide::Left);
        assert_eq!(ws.column(PaneSide::Left).active().id(), left_target);
        assert_eq!(
            ws.column(PaneSide::Right).active_index(),
            right_index_before
        );
        assert_eq!(tab_state(&ws), state_before);

        // An inactive-pane target activates both the named tab and its owner.
        let right_target = ws.column(PaneSide::Right).tab(1).expect("right tab 1").id();
        let left_index_before = ws.column(PaneSide::Left).active_index();
        let state_before = tab_state(&ws);
        ws.activate_tab_by_id(right_target)
            .expect("inactive-pane activation must succeed");
        assert_eq!(ws.active_side(), PaneSide::Right);
        assert_eq!(ws.column(PaneSide::Right).active().id(), right_target);
        assert_eq!(ws.column(PaneSide::Left).active_index(), left_index_before);
        assert_eq!(tab_state(&ws), state_before);

        // Activating the already-active id is a true observable no-op.
        let active_indices_before = [
            ws.column(PaneSide::Left).active_index(),
            ws.column(PaneSide::Right).active_index(),
        ];
        let state_before = tab_state(&ws);
        ws.activate_tab_by_id(right_target)
            .expect("idempotent activation must succeed");
        assert_eq!(ws.active_side(), PaneSide::Right);
        assert_eq!(
            [
                ws.column(PaneSide::Left).active_index(),
                ws.column(PaneSide::Right).active_index(),
            ],
            active_indices_before
        );
        assert_eq!(tab_state(&ws), state_before);

        // Derive an unused id from the fixture; rejection must mutate nothing.
        let unknown_raw = [PaneSide::Left, PaneSide::Right]
            .into_iter()
            .flat_map(|side| ws.column(side).tabs().iter().map(|tab| tab.id().get()))
            .max()
            .expect("workspace has tabs")
            + 1;
        let active_side_before = ws.active_side();
        let active_indices_before = [
            ws.column(PaneSide::Left).active_index(),
            ws.column(PaneSide::Right).active_index(),
        ];
        let state_before = tab_state(&ws);
        let err = ws
            .activate_tab_by_id(TabId::new(unknown_raw))
            .expect_err("unknown id must fail");
        assert!(matches!(err, crate::CoreError::UnknownTab(id) if id == unknown_raw));
        assert_eq!(ws.active_side(), active_side_before);
        assert_eq!(
            [
                ws.column(PaneSide::Left).active_index(),
                ws.column(PaneSide::Right).active_index(),
            ],
            active_indices_before
        );
        assert_eq!(tab_state(&ws), state_before);
    }
}
