//! Active [`FindSession`] on [`Workspace`]: start / cancel / jump /
//! feed-to-listbox (Phase 6 find-files).

use helm_api::WindowResult;
use helm_vfs::VPath;

use crate::error::{CoreError, Result};
use crate::find::{FindQuery, FindSession};
use crate::listing::EntryId;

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

    /// Results-cursor index used when `find.jump` omits `index`.
    pub fn find_cursor(&self) -> usize {
        self.find_cursor
    }

    /// Set the find-results cursor (clamped by callers / jump).
    pub fn set_find_cursor(&mut self, index: usize) {
        self.find_cursor = index;
    }

    /// `find.start`: cancel any prior session, then start a new walk.
    ///
    /// `root` omitted → active pane path. Uses the workspace mounted VFS.
    pub fn start_find(
        &mut self,
        name: impl Into<String>,
        content: Option<String>,
        root: Option<VPath>,
    ) -> Result<()> {
        if let Some(prev) = self.find_session.take() {
            prev.cancel();
        }
        let root = root.unwrap_or_else(|| self.column(self.active_side()).active().path().clone());
        let session = FindSession::start(self.vfs_provider(), FindQuery::new(root, name, content))?;
        self.find_session = Some(session);
        self.find_cursor = 0;
        Ok(())
    }

    /// `find.cancel`: stop the active session. No-op-as-error when none.
    pub fn cancel_find(&mut self) -> Result<()> {
        let Some(session) = self.find_session.as_ref() else {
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
            let tab = self.column(side).active();
            if let Some(id) = entry_id_named(tab.session(), &leaf) {
                self.column_mut(side).active_mut().set_cursor(Some(id));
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

        let tab = self.column_mut(side).active_mut();
        for name in &names {
            if let Some(id) = entry_id_named(tab.session(), name) {
                tab.selection_mut().insert(id);
            }
        }
        Ok(())
    }
}

fn entry_id_named(session: &crate::session::ListingSession, name: &str) -> Option<EntryId> {
    let total = session.query_window(0, u32::MAX).total;
    for i in 0..total {
        if let Some(id) = session.id_at(i) {
            if session.entry(id).map(|r| r.name).as_deref() == Some(name) {
                return Some(id);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::PaneSide;
    use crate::workspace::commands::build_registry;
    use helm_testkit::FakeVfs;
    use helm_vfs::MountTable;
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
