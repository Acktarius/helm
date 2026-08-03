//! `impl Workspace`: tab lifecycle (Task 5.6) — new tab, close tab, switch
//! the active tab within a column.

use crate::command::PaneSide;
use crate::error::Result;

use super::tab::Tab;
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
        let path = self.column(side).active().path().clone();
        let session = open_session(&self.mounts, &path, &self.clock)?;
        let id = self.alloc_tab_id();
        self.bus.spawn_pump(side, id, session.events());
        self.column_mut(side).push_tab(Tab::new(id, path, session));
        self.mark_session_dirty();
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
        self.column_mut(side).close_tab(index)?;
        self.mark_session_dirty();
        Ok(())
    }

    /// `tab.close` as the registry handler actually invokes it: the active
    /// side's active tab.
    pub fn close_active_tab(&mut self) -> Result<()> {
        let side = self.active_side();
        let index = self.column(side).active_index();
        self.close_tab(side, index)
    }

    /// Switch `side`'s active tab to `index`.
    pub fn set_active_tab(&mut self, side: PaneSide, index: usize) -> Result<()> {
        self.column_mut(side).set_active(index)?;
        self.mark_session_dirty();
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
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        wait_complete(ws.column(PaneSide::Left).active().session());
        wait_complete(ws.column(PaneSide::Right).active().session());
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
        assert_eq!(column.active().path(), &vp("/a"));
    }

    #[test]
    fn new_tab_opens_an_independent_session_not_a_shared_one() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.new_tab(PaneSide::Left).expect("new tab must succeed");
        wait_complete(ws.column(PaneSide::Left).active().session());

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
                .session()
                .query_window(0, 10)
                .total,
            0
        );
        assert_eq!(
            ws.column(PaneSide::Left)
                .tab(0)
                .expect("tab 0")
                .session()
                .filter(),
            None,
            "the original tab's filter must be untouched"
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
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/a"));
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
}
