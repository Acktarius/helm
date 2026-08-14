//! Active [`FindSession`] on [`Workspace`]: start / stop / cancel / jump /
//! feed-to-listbox (Phase 6 find-files + power-search filters).

use helm_api::WindowResult;
use helm_vfs::VPath;

use crate::command::{FindStartArgs, FindTargetArg};
use crate::error::{CoreError, Result};
use crate::find::{FindFilters, FindQuery, FindSession, FindTarget};

use super::history::HistoryMode;
use super::Workspace;

/// Parent of `path`, or `None` at mount root.
fn parent_of(path: &VPath) -> Option<VPath> {
    let segments = path.segments();
    if segments.is_empty() {
        return None;
    }
    Some(VPath::from_segments(
        segments[..segments.len() - 1].to_vec(),
    ))
}

/// Current unix time in seconds. The workspace [`crate::Clock`] is
/// `Instant`-based (no wall time), so `modified_within_days` converts
/// through [`std::time::SystemTime`] here — 0 on a pre-epoch clock.
fn unix_now_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl Workspace {
    /// Borrow the active find session, if any.
    pub fn find_session(&self) -> Option<&FindSession> {
        self.find_session.as_ref()
    }

    /// Bounded window over find hits (same wire shape as listings).
    pub fn query_find_window(&self, offset: u64, len: u32) -> Option<WindowResult> {
        self.find_session
            .as_ref()
            .map(|s| s.query_window(offset, len))
    }

    /// Entries scanned by the active find walk so far (`None` without a
    /// session) — progress feedback for the `Query::Find` handler.
    pub fn find_scanned(&self) -> Option<u64> {
        self.find_session.as_ref().map(FindSession::scanned)
    }

    /// Results-cursor index used when `find.jump` omits `index`.
    pub fn find_cursor(&self) -> usize {
        self.find_cursor
    }

    /// Set the find-results cursor (clamped by callers / jump).
    pub fn set_find_cursor(&mut self, index: usize) {
        self.find_cursor = index;
    }

    /// `find.start`: start a new walk, replacing any prior session.
    ///
    /// `root` omitted → active pane path. Uses the workspace mounted VFS.
    /// An invalid regex name pattern fails BEFORE the prior session is
    /// touched, so a rejected start never destroys running results.
    pub fn start_find(&mut self, args: FindStartArgs) -> Result<()> {
        let root = match args.root {
            Some(raw) => Some(VPath::parse(&raw)?),
            None => None,
        };
        let root = root.unwrap_or_else(|| self.column(self.active_side()).active().path().clone());
        let filters = FindFilters {
            case_sensitive: args.match_case,
            regex: args.regex,
            whole_words: args.whole_words,
            target: match args.target {
                None | Some(FindTargetArg::All) => FindTarget::All,
                Some(FindTargetArg::Files) => FindTarget::Files,
                Some(FindTargetArg::Dirs) => FindTarget::Dirs,
            },
            size_min: args.size_min,
            size_max: args.size_max,
            modified_after: args
                .modified_within_days
                .map(|days| unix_now_seconds().saturating_sub(i64::from(days) * 86_400)),
            modified_before: None,
            max_depth: args.max_depth,
        };
        let query = FindQuery::new(root, args.name, args.content).with_filters(filters);
        // Validates the name regex (typed error, nothing spawned) before the
        // prior session is cancelled.
        let session = FindSession::start(self.vfs_provider(), query)?;
        if let Some(prev) = self.find_session.take() {
            prev.cancel();
        }
        self.find_session = Some(session);
        self.find_cursor = 0;
        Ok(())
    }

    /// `find.stop`: signal the worker to finish (same stop semantics as
    /// cancel — phase settles Complete) but KEEP the session so its hits
    /// stay queryable, unlike [`Self::cancel_find`] which drops it.
    pub fn stop_find(&mut self) -> Result<()> {
        let Some(session) = self.find_session.as_ref() else {
            return Err(CoreError::NoFindSession);
        };
        session.cancel();
        Ok(())
    }

    /// `find.cancel`: stop the active session and drop it so a fresh
    /// `Query::Find` / second cancel sees [`CoreError::NoFindSession`].
    /// Esc uses this path; Close-without-cancel leaves the session for resume.
    pub fn cancel_find(&mut self) -> Result<()> {
        let Some(session) = self.find_session.take() else {
            return Err(CoreError::NoFindSession);
        };
        session.cancel();
        Ok(())
    }

    /// `find.jump`: navigate the active pane to the hit's parent and place
    /// the cursor on the file when it appears in the listing.
    pub fn jump_find(&mut self, index: Option<u64>) -> Result<()> {
        let (parent, leaf, idx) = {
            let session = self.find_session.as_ref().ok_or(CoreError::NoFindSession)?;
            let idx = index.map(|i| i as usize).unwrap_or(self.find_cursor);
            let total = session.query_window(0, 0).total;
            let hit = session.hit_at(idx).ok_or(CoreError::FindHitOutOfRange {
                index: idx as u64,
                total,
            })?;
            let parent = parent_of(&hit.path).unwrap_or_else(|| VPath::from_segments(Vec::new()));
            (parent, hit.display_name.clone(), idx)
        };
        self.find_cursor = idx;

        let side = self.active_side;
        let tab_index = self.column(side).active_index();
        self.navigate_tab(side, tab_index, parent, HistoryMode::Push)?;

        // Wait until the new listing finishes (or the leaf appears) so the
        // cursor can target the hit when present — FakeVfs completes without
        // a wall-clock budget in assertions; this is completeness, not timing.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            // `set_cursor_to_basename` resolves the name and records the
            // enumeration it came from in ONE lock hold. This loop can spin
            // for up to five seconds after `navigate_tab` while the listing
            // streams, and `session.rs` escalates an ordinary `NotFound`
            // stat race into a full `Rescan` — so one can, and in the test
            // below reliably does, land right here. Resolving the name and
            // recording the epoch separately would file a CURRENT id under a
            // STALE epoch, and every epoch-checked reader would then refuse
            // a cursor the user can see.
            //
            // `active_tab_mut` first for its `select.toggle_size`
            // cancellation, which only it can reach.
            let tab = self.active_tab_mut();
            if tab.set_cursor_to_basename(&leaf) {
                // Direct tab set_cursor bypasses land_cursor_at; sync QV here
                // so a jump lands on a preview when quick-view is enabled.
                self.sync_quick_view();
                break;
            }
            if tab.session().is_complete() || std::time::Instant::now() >= deadline {
                break;
            }
            std::thread::yield_now();
        }
        Ok(())
    }

    /// `find.feed_to_listbox`: select hits whose parent equals the active
    /// pane's current path. Other hits remain listed for jump only.
    pub fn feed_find_to_listbox(&mut self) -> Result<()> {
        let pane_path = self.column(self.active_side()).active().path().clone();
        let names = {
            let session = self.find_session.as_ref().ok_or(CoreError::NoFindSession)?;
            let total = session.query_window(0, 0).total as usize;
            let mut names: Vec<String> = Vec::new();
            for i in 0..total {
                let Some(hit) = session.hit_at(i) else {
                    continue;
                };
                let parent =
                    parent_of(&hit.path).unwrap_or_else(|| VPath::from_segments(Vec::new()));
                if parent.segments() == pane_path.segments() {
                    names.push(hit.display_name);
                }
            }
            names
        };

        let side = self.active_side;
        // Ensure listing is complete enough to resolve names (same budget as jump).
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !self.column(side).active().session().is_complete()
            && std::time::Instant::now() < deadline
        {
            std::thread::yield_now();
        }

        // `select_basenames` resolves every name and records the enumeration
        // they came from in ONE lock hold, for the reason `jump_find` gives
        // above: ids resolved from the CURRENT enumeration must not be filed
        // under a STALE cached epoch, or `Tab::rows_within_epoch` refuses a
        // selection the user can see ticked.
        //
        // **Behaviour note:** this is additive as before, EXCEPT when a
        // `Rescan` has landed since this tab last reconciled — then the
        // pre-existing selection belonged to a superseded enumeration and is
        // dropped rather than merged (merging would mix two id spaces). The
        // user sees the fed hits alone instead of the fed hits plus whatever
        // was ticked before the rescan. `active_tab_mut` would have cleared
        // that selection anyway; this only makes the point at which it goes
        // deterministic.
        //
        // `active_tab_mut` first for its `select.toggle_size` cancellation,
        // which only it can reach. `side` is `self.active_side` above, which
        // is the tab it operates on.
        let tab = self.active_tab_mut();
        tab.select_basenames(&names);
        Ok(())
    }
}

// `entry_id_named` used to live here: a basename→id scan that took the table
// lock once per candidate row and told the caller nothing about which
// enumeration the id came from. Both call sites now use
// `Tab::set_cursor_to_basename` / `Tab::select_basenames`, which resolve and
// record the epoch in one lock hold (ADR-0011).

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::PaneSide;
    use crate::workspace::commands::build_registry;
    use helm_testkit::FakeVfs;
    use helm_vfs::{MountTable, VfsProvider};
    use serde_json::json;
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

    /// Parks exactly ONE `list` call, so a test can hold an enumeration open
    /// while something else happens on another thread.
    ///
    /// One, not all: the `Rescan` this exists to let land does its own
    /// `list`, and parking that too would deadlock rather than open a window
    /// — which is also why the testkit's own `FaultRule::hang` cannot serve
    /// here (`FakeVfs::check` holds the fault-schedule mutex across
    /// `HangGate::await_release`, so hanging `list` blocks the watch worker's
    /// rescan as well). Blocking happens *before* delegating, so no `FakeVfs`
    /// lock and no listing-table lock is held while parked.
    #[derive(Default)]
    struct ListGate {
        state: std::sync::Mutex<GateState>,
        signal: std::sync::Condvar,
    }

    #[derive(Default, PartialEq, Clone, Copy)]
    enum GateState {
        /// Calls pass straight through.
        #[default]
        Open,
        /// The next call parks.
        Armed,
        /// A call is parked right now.
        Parked,
        /// The parked call may proceed; later calls pass through.
        Released,
    }

    impl ListGate {
        fn arm(&self) {
            *self.state.lock().expect("gate") = GateState::Armed;
        }

        /// Called from the provider: park iff armed, exactly once.
        fn pass(&self) {
            let mut state = self.state.lock().expect("gate");
            if *state != GateState::Armed {
                return;
            }
            *state = GateState::Parked;
            self.signal.notify_all();
            while *state != GateState::Released {
                state = self.signal.wait(state).expect("gate wait");
            }
        }

        fn wait_until_parked(&self) {
            let mut state = self.state.lock().expect("gate");
            let deadline = Instant::now() + Duration::from_secs(30);
            while *state != GateState::Parked {
                assert!(Instant::now() < deadline, "no list call ever parked");
                let (next, timeout) = self
                    .signal
                    .wait_timeout(state, Duration::from_millis(50))
                    .expect("gate wait");
                state = next;
                let _ = timeout;
            }
        }

        fn release(&self) {
            *self.state.lock().expect("gate") = GateState::Released;
            self.signal.notify_all();
        }
    }

    /// A `FakeVfs` whose `list` of one directory can be parked by a
    /// [`ListGate`].
    ///
    /// **Only `capabilities`, `list`, `metadata` and `watch` are delegated** —
    /// exactly what opening and watching a listing needs. Everything else
    /// (`read`, `write`, `mkdir`, `delete`, `rename`, `to_os_path`, …) falls
    /// through to the trait's defaults and answers `Unsupported`, even though
    /// `capabilities()` reports the inner `FakeVfs`'s full set. Anyone reusing
    /// this for a test that touches files must delegate those first.
    struct GatedVfs {
        inner: Arc<FakeVfs>,
        gate: Arc<ListGate>,
        gated: VPath,
    }

    impl VfsProvider for GatedVfs {
        fn capabilities(&self) -> helm_vfs::Capabilities {
            self.inner.capabilities()
        }

        fn list(
            &self,
            path: &VPath,
            opts: helm_vfs::ListOptions,
        ) -> helm_vfs::Result<helm_vfs::ListingStream> {
            if path.segments() == self.gated.segments() {
                self.gate.pass();
            }
            self.inner.list(path, opts)
        }

        fn metadata(&self, path: &VPath) -> helm_vfs::Result<helm_vfs::Metadata> {
            self.inner.metadata(path)
        }

        fn watch(&self, path: &VPath) -> helm_vfs::Result<helm_vfs::WatchStream> {
            self.inner.watch(path)
        }
    }

    fn wait_listing(session: &crate::session::ListingSession) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !session.is_complete() && Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(session.is_complete(), "listing never completed");
    }

    fn wait_find(session: &FindSession) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !session.is_complete() && Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(session.is_complete(), "find never completed");
    }

    fn workspace(vfs: FakeVfs, left: &str, right: &str) -> Workspace {
        let ws = Workspace::new(mounts(vfs), vp(left), vp(right)).expect("workspace");
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());
        ws
    }

    fn selected_names(ws: &Workspace) -> Vec<String> {
        let tab = ws.column(ws.active_side()).active();
        let mut names: Vec<String> = tab
            .selection()
            .iter()
            .filter_map(|id| tab.session().entry(*id).map(|r| r.name))
            .collect();
        names.sort();
        names
    }

    fn cursor_name(ws: &Workspace) -> Option<String> {
        let tab = ws.column(ws.active_side()).active();
        tab.cursor()
            .and_then(|id| tab.session().entry(id))
            .map(|r| r.name)
    }

    #[test]
    fn jump_navigates_active_pane_to_hit_parent_and_targets_file() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/elsewhere")
            .dir("/dir")
            .file("/dir/file.txt", 1)
            .file("/elsewhere/other.txt", 1)
            .build();
        let mut ws = workspace(vfs, "/elsewhere", "/");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(
                &mut ws,
                "find.start",
                json!({ "name": "file.txt", "root": "/" }),
            )
            .expect("find.start");
        wait_find(ws.find_session().expect("session"));

        registry
            .dispatch(&mut ws, "find.jump", json!({ "index": 0 }))
            .expect("find.jump");

        wait_listing(ws.column(PaneSide::Left).active().session());
        assert_eq!(
            ws.column(PaneSide::Left).active().path(),
            &vp("/dir"),
            "jump must open the hit's parent"
        );
        assert_eq!(
            cursor_name(&ws).as_deref(),
            Some("file.txt"),
            "cursor must target the hit file when listed"
        );
    }

    #[test]
    fn feed_to_listbox_selects_same_directory_hits_only() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/here")
            .dir("/elsewhere")
            .file("/here/a.txt", 1)
            .file("/here/b.txt", 1)
            .file("/elsewhere/c.txt", 1)
            .build();
        let mut ws = workspace(vfs, "/here", "/");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(
                &mut ws,
                "find.start",
                json!({ "name": "*.txt", "root": "/" }),
            )
            .expect("find.start");
        wait_find(ws.find_session().expect("session"));

        registry
            .dispatch(&mut ws, "find.feed_to_listbox", json!(null))
            .expect("feed");

        assert_eq!(
            selected_names(&ws),
            vec!["a.txt".to_owned(), "b.txt".to_owned()],
            "only same-directory hits must be selected"
        );
    }

    /// Review finding (false refusal): `find.feed_to_listbox` resolves its
    /// ids from the CURRENT enumeration, but used to insert them via
    /// `column_mut(side).active_mut()`, which never runs
    /// `sync_enumeration_epoch`. After a `Rescan` that left the tab's cached
    /// epoch behind, the tab then held current ids under a stale epoch — and
    /// the F60 read guard refused a selection the user could see ticked.
    ///
    /// The discriminating assertion is `chosen_paths`, not `selected_names`:
    /// the selection *displays* correctly either way (it resolves against
    /// the live table), so only asking a file command to act on it can tell
    /// the two states apart.
    ///
    /// It also covers the selection-model spec's "drop rather than merge"
    /// clause, which `Tab::adopt_epoch_of`'s `selection.clear()` is the sole
    /// enforcement of. A selection seeded BEFORE the rescan is what makes
    /// that line load-bearing: merging would file the seeded id — which now
    /// names a different entry — alongside the fed ones under a single
    /// current epoch, leaving nothing for any reader to refuse. That is F60
    /// re-entered through the write side, so the fixture is built so the
    /// seeded id aliases a file that is NOT among the hits, and
    /// `chosen_paths` would surface it.
    #[test]
    fn feed_to_listbox_after_a_rescan_produces_a_selection_file_commands_can_act_on() {
        let vfs = Arc::new(
            FakeVfs::builder()
                .dir("/")
                .dir("/here")
                .file("/here/a.txt", 1)
                .file("/here/b.txt", 1)
                // Two non-matching files after the hits in enumeration order,
                // so the seeded id's slot survives the rescan's shift and
                // lands on an entry the `*.txt` feed never selects.
                .file("/here/y.dat", 1)
                .file("/here/z.dat", 1)
                .build(),
        );
        let script = vfs.watch_script(&vp("/here"));
        let mut table = MountTable::new();
        table.mount(
            VPath::from_segments(Vec::new()),
            Arc::clone(&vfs) as Arc<dyn helm_vfs::VfsProvider + Send + Sync>,
        );
        let mut ws = Workspace::new(table, vp("/here"), vp("/")).expect("workspace must open");
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());
        let registry = build_registry().expect("registry");

        // A selection made BEFORE the rescan — the state the "drop rather
        // than merge" clause exists for.
        let seeded = {
            let tab = ws.column(PaneSide::Left).active();
            let total = tab.session().query_window(0, u32::MAX).total;
            let id = (0..total)
                .filter_map(|i| tab.session().id_at(i))
                .find(|id| tab.session().entry(*id).map(|row| row.name).as_deref() == Some("z.dat"))
                .expect("z.dat must be listed");
            ws.column_mut(PaneSide::Left)
                .active_mut()
                .selection_mut()
                .insert(id);
            id
        };

        // Land a rescan the tab has not reconciled against, so its cached
        // epoch is behind when the feed runs. `sub` sorts first, shifting
        // every later id down one slot.
        vfs.mkdir(&vp("/here/sub")).expect("mkdir must succeed");
        script.emit(helm_vfs::WatchEvent {
            path: vp("/here"),
            kind: helm_vfs::WatchEventKind::Rescan,
        });
        let deadline = Instant::now() + Duration::from_secs(30);
        while ws
            .column(PaneSide::Left)
            .active()
            .session()
            .enumeration_epoch()
            == 0
        {
            assert!(Instant::now() < deadline, "the rescan never landed");
            std::thread::yield_now();
        }

        // The seeded id now names a DIFFERENT file, and one the `*.txt` feed
        // will not select — so a merge instead of a drop is visible in
        // `chosen_paths` below rather than hidden by an overlap.
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .session()
                .entry(seeded)
                .map(|row| row.name)
                .as_deref(),
            Some("y.dat"),
            "fixture must discriminate: the pre-rescan selection's id must now \
             name a non-hit file"
        );

        registry
            .dispatch(
                &mut ws,
                "find.start",
                json!({ "name": "*.txt", "root": "/here" }),
            )
            .expect("find.start");
        wait_find(ws.find_session().expect("session"));
        registry
            .dispatch(&mut ws, "find.feed_to_listbox", json!(null))
            .expect("feed");

        assert_eq!(
            selected_names(&ws),
            vec!["a.txt".to_owned(), "b.txt".to_owned()],
            "the feed must select both same-directory hits, and ONLY those — \
             the pre-rescan selection belonged to a superseded enumeration \
             and must be dropped, not merged"
        );
        assert_eq!(
            ws.chosen_paths()
                .expect("a selection the user can see must be actionable"),
            vec![vp("/here/a.txt"), vp("/here/b.txt")],
            "the fed selection must resolve for a file command — refusing it \
             would tell the user nothing is chosen for a set that is visibly \
             ticked, and merging the superseded id would hand a destructive \
             command `y.dat`, which nobody selected"
        );
    }

    /// The `find.jump` half of the same false-refusal class, with the window
    /// held open deterministically rather than argued about.
    ///
    /// `jump_find` navigates and then spins up to five seconds waiting for
    /// the new listing to yield the hit's name. A `Rescan` landing inside
    /// that wait (routine — `session.rs` escalates a `NotFound` stat race
    /// into one) moves the session's epoch while the tab's cached epoch
    /// stays where `apply_navigation` left it. Setting the cursor without
    /// reconciling then records a CURRENT id under a STALE epoch, and every
    /// epoch-checked reader refuses a cursor the user can see.
    ///
    /// The gate makes it deterministic: the destination's first enumeration
    /// is parked, so the loop cannot finish early; the rescan is emitted only
    /// once that parking is observed; and the rescan's own `list` runs
    /// unparked, which is what lands the table and lets the loop proceed.
    /// The epoch assertion below proves the window was actually exercised
    /// rather than skipped.
    #[test]
    fn find_jump_leaves_the_cursor_usable_when_a_rescan_lands_during_its_wait() {
        let vfs = Arc::new(
            FakeVfs::builder()
                .dir("/")
                .dir("/start")
                .dir("/nest")
                .file("/nest/target.txt", 1)
                .build(),
        );
        let gate = Arc::new(ListGate::default());
        let provider = Arc::new(GatedVfs {
            inner: Arc::clone(&vfs),
            gate: Arc::clone(&gate),
            gated: vp("/nest"),
        });
        let mut table = MountTable::new();
        table.mount(
            VPath::from_segments(Vec::new()),
            provider as Arc<dyn VfsProvider + Send + Sync>,
        );
        let mut ws = Workspace::new(table, vp("/start"), vp("/")).expect("workspace must open");
        wait_listing(ws.column(PaneSide::Left).active().session());
        wait_listing(ws.column(PaneSide::Right).active().session());
        let registry = build_registry().expect("registry");

        registry
            .dispatch(
                &mut ws,
                "find.start",
                json!({ "name": "target.txt", "root": "/" }),
            )
            .expect("find.start");
        wait_find(ws.find_session().expect("session"));

        // Arm only now: the find walk itself lists `/nest`, and parking that
        // would stall the search instead of the jump.
        gate.arm();
        let emitter_vfs = Arc::clone(&vfs);
        let emitter_gate = Arc::clone(&gate);
        let emitter = std::thread::spawn(move || {
            // The jump's destination enumeration is parked — now land a
            // rescan on that same session, inside the jump's wait loop.
            emitter_gate.wait_until_parked();
            emitter_vfs
                .watch_script(&vp("/nest"))
                .emit(helm_vfs::WatchEvent {
                    path: vp("/nest"),
                    kind: helm_vfs::WatchEventKind::Rescan,
                });
        });

        registry
            .dispatch(&mut ws, "find.jump", json!({ "index": 0 }))
            .expect("find.jump");

        emitter.join().expect("emitter thread");
        gate.release();

        assert_eq!(
            ws.column(PaneSide::Left).active().path(),
            &vp("/nest"),
            "the jump must have navigated to the hit's parent"
        );
        assert!(
            ws.column(PaneSide::Left)
                .active()
                .session()
                .enumeration_epoch()
                > 0,
            "the rescan must have landed DURING the jump's wait — without \
             that this test proves nothing about the window"
        );
        assert_eq!(
            ws.chosen_paths()
                .expect("the cursor the jump landed must be actionable"),
            vec![vp("/nest/target.txt")],
            "a cursor set during the jump's wait must be recorded against the \
             enumeration it was resolved from — otherwise a file command \
             refuses a cursor the user can see"
        );
    }

    #[test]
    fn cancel_and_jump_without_session_are_typed_errors() {
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace(vfs, "/", "/");
        let registry = build_registry().expect("registry");

        let err = registry
            .dispatch(&mut ws, "find.cancel", json!(null))
            .expect_err("no session");
        assert!(matches!(err, CoreError::NoFindSession));

        let err = registry
            .dispatch(&mut ws, "find.jump", json!({}))
            .expect_err("no session");
        assert!(matches!(err, CoreError::NoFindSession));
    }

    /// Esc / `find.cancel` must drop the session so a fresh `Query::Find`
    /// (and a second cancel) see `NoFindSession` — matching the desktop
    /// Esc-cancel path vs Close-without-cancel resume. Stopping the worker
    /// alone while leaving `find_session: Some` made the autorun's
    /// NoFindSession assertion unreachable.
    #[test]
    fn cancel_clears_the_session_so_query_find_is_refused() {
        let vfs = FakeVfs::builder().dir("/").file("/hit.txt", 1).build();
        let mut ws = workspace(vfs, "/", "/");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(&mut ws, "find.start", json!({ "name": "hit.txt" }))
            .expect("find.start");
        wait_find(ws.find_session().expect("session after start"));

        registry
            .dispatch(&mut ws, "find.cancel", json!(null))
            .expect("find.cancel");
        assert!(
            ws.find_session().is_none(),
            "cancel must drop the session, not only stop the worker"
        );

        let err = registry
            .dispatch(&mut ws, "find.cancel", json!(null))
            .expect_err("second cancel");
        assert!(matches!(err, CoreError::NoFindSession));
    }

    #[test]
    fn invalid_regex_start_fails_and_keeps_the_prior_session() {
        let vfs = FakeVfs::builder().dir("/").file("/hit.txt", 1).build();
        let mut ws = workspace(vfs, "/", "/");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(&mut ws, "find.start", json!({ "name": "hit.txt" }))
            .expect("find.start");
        wait_find(ws.find_session().expect("session"));

        let err = registry
            .dispatch(&mut ws, "find.start", json!({ "name": "[", "regex": true }))
            .expect_err("invalid regex must fail find.start");
        assert!(
            matches!(err, CoreError::InvalidNameRegex { .. }),
            "expected InvalidNameRegex, got {err:?}"
        );

        let window = ws
            .query_find_window(0, 10)
            .expect("the rejected start must not have dropped the prior session");
        assert_eq!(
            window
                .rows
                .iter()
                .map(|r| r.name.as_str())
                .collect::<Vec<_>>(),
            vec!["/hit.txt"],
            "prior session hits must remain queryable"
        );
    }

    /// `find.stop` freezes the walk but keeps the session (Close-without-
    /// cancel semantics); `find.cancel` still drops it (Esc semantics).
    #[test]
    fn stop_keeps_hits_queryable_while_cancel_drops_the_session() {
        let vfs = FakeVfs::builder().dir("/").file("/hit.txt", 1).build();
        let mut ws = workspace(vfs, "/", "/");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(&mut ws, "find.start", json!({ "name": "hit.txt" }))
            .expect("find.start");
        wait_find(ws.find_session().expect("session"));

        registry
            .dispatch(&mut ws, "find.stop", json!(null))
            .expect("find.stop");
        let window = ws
            .query_find_window(0, 10)
            .expect("stop must keep the session queryable");
        assert_eq!(window.total, 1);
        assert!(window.complete, "stopped walk must settle as complete");

        registry
            .dispatch(&mut ws, "find.cancel", json!(null))
            .expect("find.cancel");
        assert!(
            ws.find_session().is_none(),
            "cancel must still drop the session"
        );
    }

    #[test]
    fn stop_without_session_is_a_typed_error() {
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace(vfs, "/", "/");
        let registry = build_registry().expect("registry");

        let err = registry
            .dispatch(&mut ws, "find.stop", json!(null))
            .expect_err("no session");
        assert!(matches!(err, CoreError::NoFindSession));
    }

    #[test]
    fn power_search_args_reach_the_walk_via_dispatch() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/sub")
            .file("/Top.txt", 1)
            .file("/top.log", 1)
            .build();
        let mut ws = workspace(vfs, "/", "/");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(
                &mut ws,
                "find.start",
                json!({ "name": "top", "match_case": true, "target": "files" }),
            )
            .expect("find.start");
        wait_find(ws.find_session().expect("session"));

        let window = ws.query_find_window(0, 100).expect("window");
        let paths: Vec<String> = window.rows.into_iter().map(|r| r.name).collect();
        assert_eq!(
            paths,
            vec!["/top.log".to_owned()],
            "match_case + target=files must leave only the lowercase file"
        );
    }

    #[test]
    fn modified_within_days_excludes_entries_without_mtime() {
        // FakeVfs reports no mtimes; any date filter (here derived from
        // `modified_within_days`) must exclude every entry.
        let vfs = FakeVfs::builder().dir("/").file("/hit.txt", 1).build();
        let mut ws = workspace(vfs, "/", "/");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(
                &mut ws,
                "find.start",
                json!({ "name": "hit.txt", "modified_within_days": 1 }),
            )
            .expect("find.start");
        wait_find(ws.find_session().expect("session"));

        let window = ws.query_find_window(0, 10).expect("window");
        assert_eq!(
            window.total, 0,
            "entries with no mtime must be excluded once a date filter is set"
        );
    }

    #[test]
    fn find_start_defaults_root_to_active_pane_path() {
        let vfs = FakeVfs::builder()
            .dir("/")
            .dir("/scope")
            .file("/scope/in.txt", 1)
            .file("/out.txt", 1)
            .build();
        let mut ws = workspace(vfs, "/scope", "/");
        let registry = build_registry().expect("registry");

        registry
            .dispatch(&mut ws, "find.start", json!({ "name": "*.txt" }))
            .expect("find.start");
        wait_find(ws.find_session().expect("session"));

        let paths: Vec<String> = ws
            .query_find_window(0, 100)
            .expect("window")
            .rows
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert_eq!(paths, vec!["/scope/in.txt".to_owned()]);
    }
}
