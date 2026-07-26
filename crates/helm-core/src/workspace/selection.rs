//! `impl Workspace`: the six `select.*` commands (Task 6.4-6.6), wiring
//! [`crate::selection`]'s pure operations onto the active tab plus the one
//! thing that needs live state — `select.toggle_size`'s cancellable
//! background directory-size job.
//!
//! # Scoped to the active view, always
//! `select_by_pattern`/`deselect_by_pattern`/`invert_selection`/`select_all`
//! all read [`crate::session::ListingSession::view_ids`]/
//! [`crate::session::ListingSession::matching_view_ids`] — the post-sort,
//! post-filter set — and hand that straight to [`crate::selection`]'s pure
//! functions, which never see anything outside it. A filtered-out entry is
//! therefore never selected, deselected, or inverted (see the group brief's
//! design notes and this module's own filter-scoping tests).
//!
//! # The directory-size job (Task 6.6/6.7)
//! [`Workspace::toggle_selection_and_size`] resolves the target directory's
//! provider, spawns a background thread running
//! [`crate::selection::compute_dir_size`], and returns immediately — the
//! thread reports through [`super::events::WorkspaceEvent::DirectorySize`]
//! on the SAME tagged bus every other workspace event flows through. The
//! job's cancel flag is held by a [`SizeJobHandle`] stored in
//! [`Workspace::size_jobs`], keyed by [`TabId`]; [`super::navigation::navigate_tab`]
//! — the single choke point every navigation (enter/parent/root/refresh/
//! swap/history/open-in-other-pane) funnels through — drops that tab's
//! entry on every call, which is what cancels a job whose tab has navigated
//! away (dropping [`SizeJobHandle`] sets its shared cancel flag). Starting a
//! second job on the same tab before the first finishes implicitly cancels
//! the first too (`HashMap::insert` drops the old value), which is a free
//! consequence of the same mechanism, not a separately tested requirement.
//!
//! # Rescan and the directory-size job (watch follow-up)
//! A watch `Rescan` reassigns every `EntryId` in a tab's session exactly
//! the way a navigation does, so an outstanding size job's captured id (and
//! even its target path, if the directory itself was renamed/removed and
//! recreated) is stale in the same way. Unlike navigation, though, nothing
//! calls into `Workspace` synchronously when a `Rescan` lands — it happens
//! on the session's own watch-worker thread, which has no reference back to
//! `Workspace` at all (by design: `session.rs` knows nothing about panes,
//! tabs, or size jobs). The only hook available is the SAME lazy
//! reconciliation the cursor/selection fix uses:
//! [`super::cursor::Workspace::active_tab_mut`] also drops that tab's
//! [`SizeJobHandle`] whenever it observes a moved enumeration epoch.
//!
//! This bounds the staleness window to "until the next command touches this
//! tab" rather than closing it entirely — a job that finishes and sends
//! its [`super::events::WorkspaceEvent::DirectorySize`] in the gap between
//! the `Rescan` landing and the next such command is NOT caught. Closing
//! that gap fully would mean threading a callback (or a dedicated
//! `Workspace`-owned reconciler thread polling every session's
//! `enumeration_epoch`) from the watch worker back into `Workspace`, which
//! is a materially bigger change than "wire watch into the session-opening
//! path" — deliberately not attempted here. The chosen mitigation still
//! covers the common case (the result is discarded the moment anything else
//! is done with that tab) without adding new background machinery or
//! touching `session.rs`'s deliberately pane/tab-unaware watch worker.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use helm_vfs::VfsName;

use crate::error::Result;
use crate::selection as sel;

use super::events::{TaggedEvent, WorkspaceEvent};
use super::Workspace;

/// Handle to a live, cancellable `select.toggle_size` job. Dropping it sets
/// its shared cancel flag, which [`crate::selection::compute_dir_size`]
/// polls between directory listings and once per entry — see the module
/// docs for who drops this and when.
pub(super) struct SizeJobHandle {
    cancel: Arc<AtomicBool>,
}

impl SizeJobHandle {
    pub(super) fn new(cancel: Arc<AtomicBool>) -> Self {
        Self { cancel }
    }
}

impl Drop for SizeJobHandle {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

impl Workspace {
    /// `select.toggle` (`Insert`): toggle the cursor entry's selection, then
    /// advance the cursor to the next view row. [`Self::cursor_down`]
    /// already implements exactly the "stop at the last row, don't
    /// overrun" rule this command needs (see its module docs), so this
    /// reuses it rather than re-deriving the same movement. A no-op (no
    /// toggle, no movement) when there is no cursor.
    pub fn toggle_selection(&mut self) -> Result<()> {
        let tab = self.active_tab_mut();
        let Some(id) = tab.cursor() else {
            return Ok(());
        };
        sel::toggle(tab.selection_mut(), id);
        self.cursor_down()
    }

    /// `select.pattern` (`Num +`): select every entry in the active view
    /// matching `pattern` — reuses the exact glob/substring matcher
    /// `nav.quick_filter` uses, so a filtered-out entry is never touched
    /// and the two commands can never disagree about what a pattern means.
    pub fn select_by_pattern(&mut self, pattern: &str) -> Result<()> {
        let tab = self.active_tab_mut();
        let ids = tab.session().matching_view_ids(pattern);
        sel::select(tab.selection_mut(), ids);
        Ok(())
    }

    /// `select.pattern_deselect` (`Num -`): the deselecting mirror of
    /// [`Self::select_by_pattern`].
    pub fn deselect_by_pattern(&mut self, pattern: &str) -> Result<()> {
        let tab = self.active_tab_mut();
        let ids = tab.session().matching_view_ids(pattern);
        sel::deselect(tab.selection_mut(), ids);
        Ok(())
    }

    /// `select.invert` (`Num *`): flip every entry in the active view. An
    /// entry hidden by the active filter is neither read nor written, so a
    /// hidden-but-selected entry survives an invert untouched.
    pub fn invert_selection(&mut self) -> Result<()> {
        let tab = self.active_tab_mut();
        let ids = tab.session().view_ids();
        sel::invert(tab.selection_mut(), &ids);
        Ok(())
    }

    /// `select.all` (`Ctrl+A`): select every entry in the active view.
    /// Additive, like every other operation here — an entry hidden by the
    /// active filter, even one already selected from before the filter was
    /// applied, is left exactly as it was.
    pub fn select_all(&mut self) -> Result<()> {
        let tab = self.active_tab_mut();
        let ids = tab.session().view_ids();
        sel::select(tab.selection_mut(), ids);
        Ok(())
    }

    /// `select.toggle_size` (`Space`): toggle the cursor entry's selection,
    /// and if it names a directory, kick off a cancellable background
    /// recursive size computation reporting through the event bus. Returns
    /// as soon as the background thread is spawned — never waits on the
    /// walk. A no-op beyond the toggle when there is no cursor, the cursor
    /// no longer resolves, or the entry is a file.
    pub fn toggle_selection_and_size(&mut self) -> Result<()> {
        let side = self.active_side();
        let tab_id = self.active_tab().id();

        let (id, target) = {
            let tab = self.active_tab_mut();
            let Some(id) = tab.cursor() else {
                return Ok(());
            };
            sel::toggle(tab.selection_mut(), id);

            let Some(row) = tab.session().entry(id) else {
                return Ok(());
            };
            if !row.is_dir {
                return Ok(());
            }
            let mut target = tab.path().clone();
            target.push(VfsName::from(row.name.as_str()));
            (id, target)
        };

        let (provider, relative) = self.mounts.resolve(&target)?;
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_for_job = Arc::clone(&cancel);
        let sender = self.bus.sender();
        thread::spawn(move || {
            if let Some(size) = sel::compute_dir_size(provider.as_ref(), &relative, &cancel_for_job)
            {
                let _ = sender.send(TaggedEvent {
                    side,
                    tab: tab_id,
                    event: WorkspaceEvent::DirectorySize { id, size },
                });
            }
        });
        self.size_jobs.insert(tab_id, SizeJobHandle::new(cancel));

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::PaneSide;
    use crate::listing::EntryId;
    use helm_testkit::FakeVfs;
    use helm_vfs::{
        Capabilities, ListOptions, ListingStream, MountTable, VPath, VfsProvider, WatchStream,
    };
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use super::super::TabId;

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

    fn cursor_to_name(ws: &mut Workspace, name: &str) {
        let tab = ws.column(PaneSide::Left).active();
        let total = tab.session().query_window(0, u32::MAX).total;
        for i in 0..total {
            if let Some(id) = tab.session().id_at(i) {
                if tab.session().entry(id).map(|r| r.name).as_deref() == Some(name) {
                    ws.column_mut(PaneSide::Left)
                        .active_mut()
                        .set_cursor(Some(id));
                    return;
                }
            }
        }
        panic!("no entry named {name:?} in the active view");
    }

    fn selected_names(ws: &Workspace) -> std::collections::BTreeSet<String> {
        let tab = ws.column(PaneSide::Left).active();
        tab.selection()
            .iter()
            .filter_map(|&id| tab.session().entry(id).map(|r| r.name))
            .collect()
    }

    // --- select.toggle (Insert) ---------------------------------------

    #[test]
    fn toggle_selects_the_cursor_entry_and_advances_to_the_next_row() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .file("/a/aaa.txt", 1)
            .file("/a/bbb.txt", 1)
            .build();
        let mut ws = workspace(vfs, "/a", "/a");
        cursor_to_name(&mut ws, "aaa.txt");

        ws.toggle_selection().expect("toggle must succeed");

        assert_eq!(selected_names(&ws), ["aaa.txt".to_owned()].into());
        let cursor_name = {
            let tab = ws.column(PaneSide::Left).active();
            tab.cursor()
                .and_then(|id| tab.session().entry(id))
                .map(|r| r.name)
        };
        assert_eq!(
            cursor_name.as_deref(),
            Some("bbb.txt"),
            "the cursor must advance to the following row"
        );
    }

    /// The mutation-testing guard named in the group brief: `Insert` at the
    /// FINAL view row must toggle and leave the cursor exactly where it was
    /// — not overrun past the end.
    #[test]
    fn toggle_at_the_final_row_does_not_overrun() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .file("/a/aaa.txt", 1)
            .file("/a/bbb.txt", 1)
            .build();
        let mut ws = workspace(vfs, "/a", "/a");
        cursor_to_name(&mut ws, "bbb.txt");

        ws.toggle_selection().expect("toggle must succeed");

        assert_eq!(selected_names(&ws), ["bbb.txt".to_owned()].into());
        let cursor_name = {
            let tab = ws.column(PaneSide::Left).active();
            tab.cursor()
                .and_then(|id| tab.session().entry(id))
                .map(|r| r.name)
        };
        assert_eq!(
            cursor_name.as_deref(),
            Some("bbb.txt"),
            "the cursor must stay on the final row, not overrun"
        );
    }

    #[test]
    fn toggle_with_no_cursor_is_a_no_op() {
        let vfs = FakeVfs::builder().dir("/a").file("/a/aaa.txt", 1).build();
        let mut ws = workspace(vfs, "/a", "/a");

        ws.toggle_selection().expect("no-op must not error");

        assert!(selected_names(&ws).is_empty());
        assert_eq!(ws.column(PaneSide::Left).active().cursor(), None);
    }

    // --- selection survives re-sort and filtering (Task 6.2) ----------
    //
    // These exercise the FULL stack (real `Tab`/`ListingSession`), not just
    // that nothing in this crate happens to touch `Tab::selection` on
    // sort/filter (true today, but that's `listing.rs`'s contract, not
    // this module's) — `selected_names` resolves every id through
    // `session.entry`, which the doc comment on that method says works for
    // a filtered-out id precisely because a filter narrows the VIEW, never
    // the table.

    #[test]
    fn selection_survives_a_resort_with_the_same_entries_remaining_selected() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .file("/a/aaa.txt", 5)
            .file("/a/bbb.txt", 50)
            .file("/a/ccc.txt", 500)
            .build();
        let mut ws = workspace(vfs, "/a", "/a");
        for name in ["aaa.txt", "ccc.txt"] {
            cursor_to_name(&mut ws, name);
            ws.toggle_selection().expect("select");
        }
        assert_eq!(
            selected_names(&ws),
            ["aaa.txt".to_owned(), "ccc.txt".to_owned()].into()
        );

        ws.apply_sort(helm_api::SortKey::Size, Some(helm_api::SortDirection::Desc))
            .expect("resort");

        assert_eq!(
            selected_names(&ws),
            ["aaa.txt".to_owned(), "ccc.txt".to_owned()].into(),
            "the same two entries must remain selected after a re-sort"
        );
    }

    #[test]
    fn selection_survives_filtering_and_reappears_once_the_filter_clears() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .file("/a/keep.txt", 1)
            .file("/a/hide.txt", 1)
            .build();
        let mut ws = workspace(vfs, "/a", "/a");
        cursor_to_name(&mut ws, "hide.txt");
        ws.toggle_selection().expect("select hide.txt");
        assert_eq!(selected_names(&ws), ["hide.txt".to_owned()].into());

        ws.quick_filter("keep").expect("filter hides hide.txt");
        // Genuinely hidden from the active view right now...
        assert_eq!(
            ws.column(PaneSide::Left)
                .active()
                .session()
                .query_window(0, 10)
                .total,
            1
        );
        // ...yet still in the selection set.
        assert_eq!(
            selected_names(&ws),
            ["hide.txt".to_owned()].into(),
            "a filtered-out selected entry must remain in the selection set"
        );

        ws.quick_filter("").expect("clear the filter");
        assert_eq!(
            selected_names(&ws),
            ["hide.txt".to_owned()].into(),
            "the entry reappears as selected once the filter clears"
        );
    }

    // --- pattern select/deselect/invert/select-all --------------------

    /// Fixture where table (insertion) order and VIEW order genuinely
    /// differ, and the filtered set is a strict subset — the group brief's
    /// explicit warning about non-discriminating fixtures (`FakeVfs::list`
    /// pre-sorts, so a same-order fixture would let a "scanned the whole
    /// table" bug hide behind coincidence).
    fn scoping_fixture() -> FakeVfs {
        FakeVfs::builder()
            .dir("/a")
            .file("/a/zzz.txt", 1) // view order via name-asc: keep1, keep2, other, zzz
            .file("/a/keep1.txt", 1)
            .file("/a/keep2.txt", 1)
            .file("/a/other.log", 1)
            .build()
    }

    #[test]
    fn select_by_pattern_selects_only_matching_entries_in_the_active_view() {
        let mut ws = workspace(scoping_fixture(), "/a", "/a");
        ws.quick_filter("keep").expect("quick filter");

        ws.select_by_pattern("*.txt").expect("select by pattern");

        assert_eq!(
            selected_names(&ws),
            ["keep1.txt".to_owned(), "keep2.txt".to_owned()].into()
        );
    }

    #[test]
    fn select_by_pattern_does_not_select_a_filtered_out_matching_entry() {
        let mut ws = workspace(scoping_fixture(), "/a", "/a");
        ws.quick_filter("keep1").expect("quick filter");

        // `*.txt` matches keep2.txt too, but the active filter hides it.
        ws.select_by_pattern("*.txt").expect("select by pattern");

        assert_eq!(selected_names(&ws), ["keep1.txt".to_owned()].into());
    }

    #[test]
    fn deselect_by_pattern_removes_only_matching_entries() {
        let mut ws = workspace(scoping_fixture(), "/a", "/a");
        ws.select_all().expect("select all");
        assert_eq!(selected_names(&ws).len(), 4);

        ws.deselect_by_pattern("*.txt")
            .expect("deselect by pattern");

        assert_eq!(selected_names(&ws), ["other.log".to_owned()].into());
    }

    #[test]
    fn invert_flips_the_active_view_and_leaves_a_hidden_selected_entry_alone() {
        let mut ws = workspace(scoping_fixture(), "/a", "/a");
        // Select a hidden entry before filtering, the way an id already in
        // the selection set from before a filter was applied would be.
        cursor_to_name(&mut ws, "other.log");
        ws.toggle_selection().expect("pre-select other.log");
        assert_eq!(selected_names(&ws), ["other.log".to_owned()].into());

        ws.quick_filter("keep")
            .expect("quick filter hides other.log");
        cursor_to_name(&mut ws, "keep1.txt");
        ws.toggle_selection().expect("select keep1.txt in the view");
        // cursor advanced onto keep2.txt; select it too.
        ws.toggle_selection().expect("select keep2.txt in the view");
        assert_eq!(
            selected_names(&ws),
            [
                "keep1.txt".to_owned(),
                "keep2.txt".to_owned(),
                "other.log".to_owned()
            ]
            .into()
        );

        ws.invert_selection().expect("invert");

        assert_eq!(
            selected_names(&ws),
            ["other.log".to_owned()].into(),
            "both visible entries flip off; the hidden pre-selected entry is untouched"
        );
    }

    #[test]
    fn select_all_covers_exactly_the_filtered_view() {
        let mut ws = workspace(scoping_fixture(), "/a", "/a");
        ws.quick_filter("keep").expect("quick filter");

        ws.select_all().expect("select all");

        assert_eq!(
            selected_names(&ws),
            ["keep1.txt".to_owned(), "keep2.txt".to_owned()].into()
        );
    }

    #[test]
    fn select_all_does_not_disturb_a_hidden_pre_existing_selection() {
        let mut ws = workspace(scoping_fixture(), "/a", "/a");
        cursor_to_name(&mut ws, "other.log");
        ws.toggle_selection().expect("pre-select other.log");

        ws.quick_filter("keep")
            .expect("quick filter hides other.log");
        ws.select_all().expect("select all");

        assert_eq!(
            selected_names(&ws),
            [
                "keep1.txt".to_owned(),
                "keep2.txt".to_owned(),
                "other.log".to_owned()
            ]
            .into(),
            "select-all is additive: the hidden pre-existing selection survives"
        );
    }

    // --- select.toggle_size (Space) ------------------------------------

    #[test]
    fn toggle_size_on_a_file_toggles_only_and_starts_no_computation() {
        let vfs = FakeVfs::builder().dir("/a").file("/a/f.txt", 5).build();
        let mut ws = workspace(vfs, "/a", "/a");
        cursor_to_name(&mut ws, "f.txt");

        ws.toggle_selection_and_size().expect("toggle must succeed");

        assert_eq!(selected_names(&ws), ["f.txt".to_owned()].into());
        // `Listing` events from the workspace's own setup (enumeration
        // completing on each tab) are expected noise on this bus; only a
        // `DirectorySize` event would indicate a computation started.
        let events = drain_directory_size_events(&ws, Duration::from_millis(200));
        assert!(
            events.is_empty(),
            "no size computation should start for a file toggle, got {events:?}"
        );
    }

    /// A `VfsProvider` wrapping a real [`FakeVfs`] whose `list()` call for
    /// one specific path blocks on a channel until the test releases it —
    /// the same technique `session.rs`'s own tests use (`GatedProvider`) to
    /// hold a background worker paused mid-I/O so the test can drive the
    /// rest of the scenario deterministically instead of racing a
    /// background thread that, against a synchronous `FakeVfs`, would
    /// otherwise finish before the test's next line ever runs.
    struct GatedAt {
        inner: FakeVfs,
        gate_path: VPath,
        gate_rx: Mutex<Option<Receiver<()>>>,
    }

    impl VfsProvider for GatedAt {
        fn capabilities(&self) -> Capabilities {
            self.inner.capabilities()
        }

        fn list(&self, path: &VPath, opts: ListOptions) -> helm_vfs::Result<ListingStream> {
            if path == &self.gate_path {
                if let Some(rx) = self
                    .gate_rx
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take()
                {
                    let _ = rx.recv(); // blocks until the test releases the gate
                }
            }
            self.inner.list(path, opts)
        }

        fn metadata(&self, path: &VPath) -> helm_vfs::Result<helm_vfs::Metadata> {
            self.inner.metadata(path)
        }

        fn watch(&self, path: &VPath) -> helm_vfs::Result<WatchStream> {
            self.inner.watch(path)
        }
    }

    fn gated_workspace(
        left: &str,
        right: &str,
        gate_path: &str,
        vfs: FakeVfs,
    ) -> (Workspace, Sender<()>) {
        let (gate_tx, gate_rx) = mpsc::channel();
        let provider = GatedAt {
            inner: vfs,
            gate_path: vp(gate_path),
            gate_rx: Mutex::new(Some(gate_rx)),
        };
        let mut table = MountTable::new();
        table.mount(VPath::from_segments(Vec::new()), Arc::new(provider));
        let ws = Workspace::new(table, vp(left), vp(right)).expect("workspace must open");
        wait_complete(ws.column(PaneSide::Left).active().session());
        wait_complete(ws.column(PaneSide::Right).active().session());
        (ws, gate_tx)
    }

    /// Drain every `TaggedEvent` currently sitting on the bus (never
    /// blocks past `within`) and return only the `DirectorySize` ones —
    /// `Listing` events from ordinary enumeration/navigation are expected
    /// noise on this bus and must not make a "no size event" assertion
    /// fail for the wrong reason.
    fn drain_directory_size_events(ws: &Workspace, within: Duration) -> Vec<(TabId, EntryId, u64)> {
        let mut found = Vec::new();
        let deadline = Instant::now() + within;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            match ws.events().recv_timeout(remaining) {
                Ok(tagged) => {
                    if let WorkspaceEvent::DirectorySize { id, size } = tagged.event {
                        found.push((tagged.tab, id, size));
                    }
                }
                Err(_) => break,
            }
        }
        found
    }

    #[test]
    fn toggle_size_on_a_directory_returns_immediately_and_reports_asynchronously() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .dir("/a/big")
            .file("/a/big/x.txt", 3)
            .file("/a/big/y.txt", 4)
            .build();
        let (mut ws, gate_tx) = gated_workspace("/a", "/a", "/a/big", vfs);
        cursor_to_name(&mut ws, "big");

        // Dispatch returns here, BEFORE the gate is ever released — the
        // background thread is still blocked inside `provider.list("/a/big")`
        // at this point, so reaching this line at all is the proof that
        // the command did not wait on the walk.
        ws.toggle_selection_and_size()
            .expect("dispatch must return without waiting on the walk");

        gate_tx.send(()).expect("release the gate");

        let events = drain_directory_size_events(&ws, Duration::from_secs(5));
        assert_eq!(
            events.iter().map(|&(_, _, size)| size).collect::<Vec<_>>(),
            vec![7],
            "the reported size must be the real recursive total (3 + 4)"
        );
    }

    /// The mutation-testing guard the group brief calls out by name: a
    /// size computation in progress when its tab navigates away must be
    /// cancelled and must NOT land against the new listing. The gate makes
    /// this deterministic rather than a race against a synchronous
    /// `FakeVfs`: cancellation is set (by navigating) strictly before the
    /// gate is released, so the background thread's very first
    /// post-`list()` cancel check is guaranteed to already observe it.
    #[test]
    fn toggle_size_is_cancelled_when_its_tab_navigates_away_before_the_gate_releases() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .dir("/a/big")
            .file("/a/big/x.txt", 3)
            .dir("/a/other")
            .build();
        let (mut ws, gate_tx) = gated_workspace("/a", "/a", "/a/big", vfs);
        cursor_to_name(&mut ws, "big");

        ws.toggle_selection_and_size()
            .expect("dispatch must return without waiting on the walk");

        // Navigate the tab away BEFORE releasing the gate: this drops the
        // job's `SizeJobHandle` (see `navigate_tab`), setting its cancel
        // flag, strictly before the background thread can ever observe it.
        ws.navigate(PaneSide::Left, vp("/a/other"))
            .expect("navigate away");
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/a/other"));

        gate_tx.send(()).expect("release the gate");

        let events = drain_directory_size_events(&ws, Duration::from_millis(500));
        assert!(
            events.is_empty(),
            "a cancelled job must never report, got {events:?}"
        );
    }

    // --- watch follow-up: Rescan reaches a live Workspace tab -----------

    use crate::clock::test_support::LocalTestClock;

    fn workspace_with_clock(
        vfs: FakeVfs,
        left: &str,
        right: &str,
        clock: LocalTestClock,
    ) -> Workspace {
        let ws = Workspace::new_with_clock(mounts(vfs), vp(left), vp(right), Arc::new(clock))
            .expect("workspace must open");
        wait_complete(ws.column(PaneSide::Left).active().session());
        wait_complete(ws.column(PaneSide::Right).active().session());
        ws
    }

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
        }
    }

    /// Give the watch worker a real-time head start to drain a just-emitted
    /// scripted event under the CURRENT (not-yet-advanced) clock value, then
    /// move simulated time comfortably past the (session-private) 50ms
    /// debounce window. Mirrors `session.rs`'s own
    /// `settle_then_advance_past_debounce`.
    fn settle_then_advance_past_debounce(clock: &LocalTestClock) {
        std::thread::sleep(Duration::from_millis(100));
        clock.advance(Duration::from_millis(100));
    }

    /// The property already proved at the `Tab`/`ListingSession` level
    /// (`workspace::tab::tests::sync_enumeration_epoch_clears_cursor_and_selection_after_a_rescan`),
    /// now through a REAL `Workspace` — this is what makes the mechanism
    /// live rather than merely reachable in isolation: before this
    /// follow-up, `Workspace::open_session` never enabled watch at all, so
    /// a `Rescan` could not reach a workspace tab in the shipped product.
    ///
    /// Also confirms the bus tags a WATCH-DRIVEN update correctly, not only
    /// an enumeration batch — the rescan's `ListingUpdated` flows through
    /// the exact same pump `Workspace::new_with_clock` spawned at tab-open
    /// time, so it must carry that pump's `(side, tab)` tag.
    #[test]
    fn rescan_against_a_live_workspace_tab_clears_selection_and_cursor() {
        let vfs = FakeVfs::builder().dir("/a").file("/a/f.txt", 1).build();
        let script = vfs.watch_script(&vp("/a"));
        let clock = LocalTestClock::new();
        let mut ws = workspace_with_clock(vfs, "/a", "/a", clock.clone());

        let left_tab_id = ws.column(PaneSide::Left).active().id();
        cursor_to_name(&mut ws, "f.txt");
        ws.toggle_selection().expect("select f.txt");
        assert!(!selected_names(&ws).is_empty());
        assert!(ws.column(PaneSide::Left).active().cursor().is_some());

        script.emit(helm_vfs::WatchEvent {
            path: vp("/a"),
            kind: helm_vfs::WatchEventKind::Rescan,
        });
        settle_then_advance_past_debounce(&clock);

        assert!(
            wait_for(
                || ws
                    .column(PaneSide::Left)
                    .active()
                    .session()
                    .enumeration_epoch()
                    > 0,
                Duration::from_secs(5)
            ),
            "the rescan never landed"
        );

        // The rescan's own `ListingUpdated` must have reached the bus,
        // tagged with the LEFT tab — proof the pump spawned for this tab's
        // session forwards a watch-driven update the same way it forwards
        // an enumeration batch, not just at tab-open time.
        let mut saw_tagged_listing_update = false;
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            match ws.events().recv_timeout(Duration::from_millis(50)) {
                Ok(tagged) => {
                    if tagged.side == PaneSide::Left
                        && tagged.tab == left_tab_id
                        && matches!(tagged.event, WorkspaceEvent::Listing(_))
                    {
                        saw_tagged_listing_update = true;
                        break;
                    }
                }
                Err(_) => continue,
            }
        }
        assert!(
            saw_tagged_listing_update,
            "the rescan's update must arrive on the bus tagged with the left tab"
        );

        // Reconciliation is lazy (see `cursor::Workspace::active_tab_mut`) —
        // it runs on the NEXT command that touches this tab. A pattern that
        // matches nothing is a neutral trigger: it reconciles (clearing
        // cursor/selection) without touching cursor and without re-adding
        // anything to the now-empty selection, so the assertion below is
        // clean evidence of reconciliation, not a side effect of the
        // trigger command itself.
        ws.select_by_pattern("no-such-pattern-zzz")
            .expect("neutral trigger");

        assert_eq!(
            ws.column(PaneSide::Left).active().cursor(),
            None,
            "cursor must be cleared once the live tab reconciles after a rescan"
        );
        assert!(
            selected_names(&ws).is_empty(),
            "selection must be cleared once the live tab reconciles after a rescan"
        );
    }

    /// The size-job half of the same follow-up: once a `Rescan` is
    /// reconciled, an outstanding `select.toggle_size` job for that tab must
    /// be gone too — its captured `EntryId` belongs to the superseded
    /// enumeration. Checked directly against `Workspace::size_jobs` (this
    /// test lives in a descendant of the `workspace` module, so the private
    /// field is visible) rather than by racing the background thread's
    /// completion, which is the deterministic half of the story; the module
    /// docs are explicit that a job which finishes and sends BETWEEN the
    /// rescan landing and the next reconciling command is not caught by
    /// this — this test proves the bookkeeping, not that gap's absence.
    #[test]
    fn rescan_reconciliation_cancels_an_outstanding_size_job() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .dir("/a/big")
            .file("/a/big/x.txt", 3)
            .build();
        let script = vfs.watch_script(&vp("/a"));
        let clock = LocalTestClock::new();
        let mut ws = workspace_with_clock(vfs, "/a", "/a", clock.clone());

        let left_tab_id = ws.column(PaneSide::Left).active().id();
        cursor_to_name(&mut ws, "big");
        ws.toggle_selection_and_size().expect("start the size job");
        assert!(
            ws.size_jobs.contains_key(&left_tab_id),
            "the job must be tracked immediately after starting"
        );

        script.emit(helm_vfs::WatchEvent {
            path: vp("/a"),
            kind: helm_vfs::WatchEventKind::Rescan,
        });
        settle_then_advance_past_debounce(&clock);
        assert!(
            wait_for(
                || ws
                    .column(PaneSide::Left)
                    .active()
                    .session()
                    .enumeration_epoch()
                    > 0,
                Duration::from_secs(5)
            ),
            "the rescan never landed"
        );

        ws.select_by_pattern("no-such-pattern-zzz")
            .expect("neutral trigger reconciles the tab");

        assert!(
            !ws.size_jobs.contains_key(&left_tab_id),
            "a reconciled rescan must cancel (drop) the tab's outstanding size job"
        );
    }
}
