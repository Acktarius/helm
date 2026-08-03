//! `impl Workspace`: navigation (Tasks 5.3 + 5.4), per-tab directory history
//! (Task 5.5), and the two plain-method commands (quick filter, sort) that
//! forward straight onto a tab's `ListingSession` (Task 5.10 — see
//! [`super::commands`]'s module docs for why `set_sort` has no registry
//! command id to attach to).

use std::sync::Arc;

use helm_api::{SortDirection as ApiSortDirection, SortKey as ApiSortKey};
use helm_vfs::{
    is_archive_extension, sniff_archive, ArchiveKind, MountedProvider, SevenZArchiveProvider,
    TarArchiveProvider, VPath, VfsName, VfsProvider, ZipArchiveProvider,
};

use crate::command::PaneSide;
use crate::dispatch::{to_core_sort_direction, to_core_sort_key};
use crate::error::{CoreError, Result};
use crate::listing::{SortDirection, SortKey};

use super::history::HistoryMode;
use super::tab::Tab;
use super::{open_session, side_label, Workspace};

/// Parent of `path`, or `None` if `path` is already the mount root (no
/// segments) — the "parent at root" no-op case every caller of this checks
/// for.
fn parent_of(path: &VPath) -> Option<VPath> {
    let segments = path.segments();
    if segments.is_empty() {
        return None;
    }
    Some(VPath::from_segments(
        segments[..segments.len() - 1].to_vec(),
    ))
}

/// The directory `tab`'s cursor would navigate into, or `None` if there is
/// no cursor, its entry no longer resolves, or it isn't a directory.
///
/// Directory navigation only — archives are handled separately by
/// [`cursor_archive_path`] so plain non-allowlisted files stay a silent
/// no-op (same shape as parent-at-root).
fn cursor_target(tab: &Tab) -> Option<VPath> {
    let id = tab.cursor()?;
    let row = tab.session().entry(id)?;
    if !row.is_dir {
        return None;
    }
    let mut child = tab.path().clone();
    child.push(VfsName::from(row.name.as_str()));
    Some(child)
}

/// Absolute `VPath` of an allowlisted archive under the cursor, or `None`
/// when there is no cursor / the row is a directory / the name is not on
/// the archive extension allowlist.
fn cursor_archive_path(tab: &Tab) -> Option<VPath> {
    let id = tab.cursor()?;
    let row = tab.session().entry(id)?;
    if row.is_dir || !is_archive_extension(&row.name) {
        return None;
    }
    let mut child = tab.path().clone();
    child.push(VfsName::from(row.name.as_str()));
    Some(child)
}

/// True when `path` resolves as an exact mount point (provider-relative `/`).
fn is_exact_mount_point(mounts: &MountedProvider, path: &VPath) -> bool {
    match mounts.resolve(path) {
        Ok((_, relative)) => relative.segments().is_empty(),
        Err(_) => false,
    }
}

impl Workspace {
    /// Sniff `archive_abs`, mount the matching archive provider at that
    /// path on the shared table, then navigate `(side, index)` into it.
    ///
    /// On sniff failure nothing is mounted. If navigate fails after a
    /// successful mount, the mount is removed so a bad enter does not leave
    /// a dangling prefix (parent-unmount unused cleanup is task 3.2).
    fn mount_and_navigate_archive(
        &mut self,
        side: PaneSide,
        index: usize,
        archive_abs: VPath,
    ) -> Result<()> {
        let (parent, relative) = self.mounts.resolve(&archive_abs)?;
        let kind = sniff_archive(parent.as_ref(), &relative)?;
        let provider: Arc<dyn VfsProvider + Send + Sync> = match kind {
            ArchiveKind::Zip => Arc::new(ZipArchiveProvider::new(parent, relative)),
            ArchiveKind::Tar | ArchiveKind::TarGz => {
                Arc::new(TarArchiveProvider::new(parent, relative, kind))
            }
            ArchiveKind::SevenZ => Arc::new(SevenZArchiveProvider::new(parent, relative)),
            ArchiveKind::Rar => {
                #[cfg(feature = "unrar")]
                {
                    Arc::new(helm_vfs::RarArchiveProvider::new(parent, relative))
                }
                #[cfg(not(feature = "unrar"))]
                {
                    // Sniff never returns Rar without the feature; keep a typed refuse.
                    return Err(CoreError::Vfs(helm_vfs::VfsError::Unsupported {
                        op: "enter",
                    }));
                }
            }
        };
        self.mounts.mount(archive_abs.clone(), provider);
        match self.navigate_tab(side, index, archive_abs.clone(), HistoryMode::Push) {
            Ok(()) => Ok(()),
            Err(err) => {
                self.mounts.unmount(&archive_abs);
                Err(err)
            }
        }
    }

    /// Navigate the tab at `(side, index)` to `target`, recording `mode`'s
    /// history bookkeeping.
    ///
    /// # Ordering (Task 5.3)
    /// `target` is resolved and a brand new session is opened FIRST; the
    /// tab is only ever touched once that has already succeeded. A failed
    /// `open_session` returns here with the tab completely untouched — its
    /// path, session, cursor, selection, and history are exactly what they
    /// were before this call. See [`Tab::apply_navigation`]'s doc comment
    /// for the rest of this guarantee.
    pub(super) fn navigate_tab(
        &mut self,
        side: PaneSide,
        index: usize,
        target: VPath,
        mode: HistoryMode,
    ) -> Result<()> {
        let tab_id = self
            .column(side)
            .tab(index)
            .ok_or_else(|| CoreError::TabIndexOutOfRange {
                side: side_label(side),
                index,
                count: self.column(side).tabs().len(),
            })?
            .id();

        // The fallible step: resolve + open. Nothing about the tab has been
        // touched yet, and nothing below can fail.
        let new_session = open_session(&self.mounts, &target, &self.clock)?;

        self.bus.spawn_pump(side, tab_id, new_session.events());
        // `tab_id` was already validated above, and nothing between then and
        // here could have removed the tab (no other borrow of `self` was
        // live), so this lookup cannot fail.
        if let Some(tab) = self.column_mut(side).tab_mut(index) {
            tab.apply_navigation(target, new_session, mode);
        }
        // Drop (and so cancel — see `SizeJobHandle`) any `select.toggle_size`
        // job outstanding for this tab: its `EntryId` and target path belong
        // to the enumeration this navigation just superseded, so a computed
        // size may no longer even name a directory, let alone the same one.
        // Every navigation (enter/parent/root/refresh/swap/history/
        // open-in-other-pane) funnels through this one function, so this is
        // the single place that needs to know about size jobs at all.
        self.size_jobs.remove(&tab_id);
        // Navigation clears the tab cursor; refresh (or clear) the quick-view
        // overlay so a prior file preview cannot outlive the cwd change.
        self.sync_quick_view();
        self.mark_session_dirty();
        Ok(())
    }

    /// Navigate the active tab of `side` to `target` (a plain, registry-free
    /// entry point — e.g. for a future `Command::Navigate`, and for tests).
    pub fn navigate(&mut self, side: PaneSide, target: VPath) -> Result<()> {
        let index = self.column(side).active_index();
        self.navigate_tab(side, index, target, HistoryMode::Push)
    }

    /// `nav.enter`: navigate the active side's active tab into the
    /// directory under its cursor, or mount+enter an allowlisted archive.
    /// A no-op when there's no cursor, or the cursor is on a plain
    /// non-allowlisted file.
    pub fn enter(&mut self) -> Result<()> {
        let side = self.active_side;
        let index = self.column(side).active_index();
        if let Some(target) = cursor_target(self.column(side).active()) {
            return self.navigate_tab(side, index, target, HistoryMode::Push);
        }
        if let Some(archive) = cursor_archive_path(self.column(side).active()) {
            return self.mount_and_navigate_archive(side, index, archive);
        }
        Ok(())
    }

    /// `nav.parent`: navigate the active side's active tab to its parent
    /// directory. A no-op at the mount root (workspace-session spec:
    /// "parent at the mount root leaves the tab at root and raises no
    /// error").
    ///
    /// When leaving an exact mount root (archive enter), the mount is
    /// unmounted after a successful navigate if no tab cwd remains under
    /// that prefix (workspace-session: parent-out unmounts when unused).
    pub fn parent(&mut self) -> Result<()> {
        let side = self.active_side;
        let index = self.column(side).active_index();
        let current = self.column(side).active().path().clone();
        let Some(target) = parent_of(&current) else {
            return Ok(());
        };
        let leaving_exact_mount = is_exact_mount_point(&self.mounts, &current);
        self.navigate_tab(side, index, target, HistoryMode::Push)?;
        if leaving_exact_mount
            && !current.segments().is_empty()
            && !self.any_tab_under_prefix(&current)
        {
            self.mounts.unmount(&current);
        }
        Ok(())
    }

    /// True when any tab's path is `prefix` or a longer path under it.
    fn any_tab_under_prefix(&self, prefix: &VPath) -> bool {
        let prefix_segs = prefix.segments();
        for side in [PaneSide::Left, PaneSide::Right] {
            for tab in self.column(side).tabs() {
                let segs = tab.path().segments();
                if prefix_segs.len() <= segs.len() && prefix_segs == &segs[..prefix_segs.len()] {
                    return true;
                }
            }
        }
        false
    }

    /// `nav.root`: navigate the active side's active tab to the mount root.
    /// A no-op if already there.
    pub fn root(&mut self) -> Result<()> {
        let side = self.active_side;
        let index = self.column(side).active_index();
        if self.column(side).active().path().segments().is_empty() {
            return Ok(());
        }
        self.navigate_tab(
            side,
            index,
            VPath::from_segments(Vec::new()),
            HistoryMode::Push,
        )
    }

    /// `nav.refresh`: re-open the active side's active tab at its current
    /// path — a fresh session (and so a fresh `EntryId` space; cursor and
    /// selection reset along with it, same as any other navigation), but no
    /// history stack change.
    pub fn refresh(&mut self) -> Result<()> {
        let side = self.active_side;
        let index = self.column(side).active_index();
        let target = self.column(side).active().path().clone();
        self.navigate_tab(side, index, target, HistoryMode::Refresh)
    }

    /// `panel.swap`: swap the two columns' active tabs' paths — left
    /// navigates to what right was showing and vice versa.
    pub fn swap_panes(&mut self) -> Result<()> {
        let left_path = self.left.active().path().clone();
        let right_path = self.right.active().path().clone();
        let left_index = self.left.active_index();
        let right_index = self.right.active_index();

        self.navigate_tab(PaneSide::Left, left_index, right_path, HistoryMode::Push)?;
        self.navigate_tab(PaneSide::Right, right_index, left_path, HistoryMode::Push)?;
        Ok(())
    }

    /// `nav.open_in_other_pane`: open the directory (or allowlisted archive)
    /// under the SOURCE pane's cursor into `target_side` — the source is
    /// structurally `target_side.other()` (see [`PaneSide::other`]'s doc
    /// comment), not whatever the workspace's active side happens to be, so
    /// the command behaves the same regardless of which side is active. A
    /// no-op under the same conditions as [`Self::enter`].
    pub fn open_in_other_pane(&mut self, target_side: PaneSide) -> Result<()> {
        let source_side = target_side.other();
        let source = self.column(source_side).active();
        let index = self.column(target_side).active_index();
        if let Some(target) = cursor_target(source) {
            return self.navigate_tab(target_side, index, target, HistoryMode::Push);
        }
        if let Some(archive) = cursor_archive_path(source) {
            return self.mount_and_navigate_archive(target_side, index, archive);
        }
        Ok(())
    }

    /// `nav.history_back`: navigate the active tab to the previous entry on
    /// its back stack. A no-op if the back stack is empty.
    pub fn history_back(&mut self) -> Result<()> {
        let side = self.active_side;
        let index = self.column(side).active_index();
        let Some(target) = self.column(side).active().peek_history_back().cloned() else {
            return Ok(());
        };
        self.navigate_tab(side, index, target, HistoryMode::Back)
    }

    /// `nav.history_forward`: the mirror of [`Self::history_back`].
    pub fn history_forward(&mut self) -> Result<()> {
        let side = self.active_side;
        let index = self.column(side).active_index();
        let Some(target) = self.column(side).active().peek_history_forward().cloned() else {
            return Ok(());
        };
        self.navigate_tab(side, index, target, HistoryMode::Forward)
    }

    /// `nav.quick_filter`: set the active tab's filter pattern. Does not
    /// replace the session — [`crate::ListingSession::set_filter`] mutates
    /// the live view in place, same as any other `ListingSession` setter.
    pub fn quick_filter(&mut self, pattern: &str) -> Result<()> {
        self.column(self.active_side)
            .active()
            .session()
            .set_filter(pattern);
        Ok(())
    }

    /// Set the active tab's sort key/direction directly (engine types, no
    /// toggle policy). The mechanical primitive [`Self::apply_sort`] builds
    /// on for `view.sort`.
    pub fn set_sort(&mut self, key: SortKey, direction: SortDirection) {
        self.column(self.active_side)
            .active()
            .session()
            .set_sort(key, direction);
    }

    /// `view.sort`: apply `key`/`direction` (helm-api's wire types, mapped
    /// onto the engine's own via [`to_core_sort_key`]/
    /// [`to_core_sort_direction`] — the same mapping
    /// [`crate::dispatch::handle_command`] uses) to the active tab.
    ///
    /// `direction` absent is Total Commander's "click the same column
    /// header again to reverse it": if `key` already matches the active
    /// tab's current sort key, its current direction flips; otherwise the
    /// new key starts ascending. An explicit `direction` is always
    /// absolute — never toggled — which is also what makes a chord like
    /// `Ctrl+F6 -> {key: size, direction: desc}` deterministic no matter
    /// what the tab was previously sorted by.
    pub fn apply_sort(
        &mut self,
        key: ApiSortKey,
        direction: Option<ApiSortDirection>,
    ) -> Result<()> {
        let core_key = to_core_sort_key(key);
        let core_direction = match direction {
            Some(direction) => to_core_sort_direction(direction),
            None => {
                let (current_key, current_direction) =
                    self.column(self.active_side).active().session().sort();
                if current_key == core_key {
                    match current_direction {
                        SortDirection::Asc => SortDirection::Desc,
                        SortDirection::Desc => SortDirection::Asc,
                    }
                } else {
                    SortDirection::Asc
                }
            }
        };
        self.set_sort(core_key, core_direction);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use helm_testkit::FakeVfs;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    fn vp(s: &str) -> VPath {
        VPath::parse(s).expect("valid test path")
    }

    fn mounts(vfs: FakeVfs) -> helm_vfs::MountTable {
        let mut table = helm_vfs::MountTable::new();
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

    fn wait_tab_complete(ws: &Workspace, side: PaneSide) {
        wait_complete(ws.column(side).active().session());
    }

    fn workspace(vfs: FakeVfs, left: &str, right: &str) -> Workspace {
        let ws = Workspace::new(mounts(vfs), vp(left), vp(right)).expect("workspace must open");
        wait_tab_complete(&ws, PaneSide::Left);
        wait_tab_complete(&ws, PaneSide::Right);
        ws
    }

    /// workspace-session spec scenario: a tab at `/a` navigating to `/a/sub`
    /// reports `/a/sub` and its window reflects that directory.
    #[test]
    fn navigate_replaces_the_session_and_reports_the_new_path() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .dir("/a/sub")
            .file("/a/sub/only.txt", 1)
            .dir("/b")
            .build();
        let mut ws = workspace(vfs, "/a", "/b");

        ws.navigate(PaneSide::Left, vp("/a/sub"))
            .expect("navigate must succeed");
        wait_tab_complete(&ws, PaneSide::Left);

        let tab = ws.column(PaneSide::Left).active();
        assert_eq!(tab.path(), &vp("/a/sub"));
        let names: Vec<String> = tab
            .session()
            .query_window(0, 10)
            .rows
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert_eq!(names, vec!["only.txt".to_owned()]);
    }

    /// workspace-session spec scenario: a tab at `/a` navigating to a
    /// nonexistent path returns a typed error and still reports `/a` with
    /// its prior contents. This is the mutation-tested guard: swap the
    /// production ordering (replace-then-open) and this must fail.
    #[test]
    fn failed_navigation_leaves_the_tab_on_its_original_path_with_prior_contents() {
        let vfs = FakeVfs::builder().dir("/a").file("/a/keep.txt", 1).build();
        let mut ws = workspace(vfs, "/a", "/a");

        let err = ws
            .navigate(PaneSide::Left, vp("/a/does-not-exist"))
            .expect_err("navigating to a nonexistent path must fail");
        assert!(matches!(err, CoreError::Vfs(_)));

        let tab = ws.column(PaneSide::Left).active();
        assert_eq!(
            tab.path(),
            &vp("/a"),
            "the tab must still be on its original path"
        );
        let names: Vec<String> = tab
            .session()
            .query_window(0, 10)
            .rows
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert_eq!(
            names,
            vec!["keep.txt".to_owned()],
            "the tab's prior contents must be intact after a failed navigation"
        );
    }

    /// workspace-session spec scenario: parent on `/a/b` navigates to `/a`.
    #[test]
    fn parent_navigates_up_one_level() {
        let vfs = FakeVfs::builder().dir("/a").dir("/a/b").build();
        let mut ws = workspace(vfs, "/a/b", "/a");
        ws.parent().expect("parent must succeed");
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/a"));
    }

    /// workspace-session spec scenario: parent at the mount root leaves the
    /// tab at root and raises no error.
    #[test]
    fn parent_at_root_is_a_no_op() {
        let vfs = FakeVfs::builder().dir("/").build();
        let mut ws = workspace(vfs, "/", "/");
        let before_generation = ws.column(PaneSide::Left).active().session().generation();

        ws.parent().expect("parent at root must not error");

        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/"));
        assert_eq!(
            ws.column(PaneSide::Left).active().session().generation(),
            before_generation,
            "a no-op parent must not even replace the session"
        );
    }

    #[test]
    fn root_navigates_to_the_mount_root() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .dir("/a/b")
            .dir("/a/b/c")
            .build();
        let mut ws = workspace(vfs, "/a/b/c", "/a");
        ws.root().expect("root must succeed");
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/"));
    }

    /// workspace-session spec scenario: swap with left at `/a` and right at
    /// `/b` results in left `/b`, right `/a`.
    #[test]
    fn swap_panes_exchanges_the_two_active_paths() {
        let vfs = FakeVfs::builder().dir("/a").dir("/b").build();
        let mut ws = workspace(vfs, "/a", "/b");
        ws.swap_panes().expect("swap must succeed");
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/b"));
        assert_eq!(ws.column(PaneSide::Right).active().path(), &vp("/a"));
    }

    #[test]
    fn enter_navigates_into_the_directory_under_the_cursor() {
        let vfs = FakeVfs::builder().dir("/a").dir("/a/sub").build();
        let mut ws = workspace(vfs, "/a", "/a");
        let sub_id = ws
            .column(PaneSide::Left)
            .active()
            .session()
            .id_at(0)
            .expect("sub at index 0");
        ws.column_mut(PaneSide::Left)
            .active_mut()
            .set_cursor(Some(sub_id));

        ws.enter().expect("enter must succeed");
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/a/sub"));
    }

    #[test]
    fn enter_with_no_cursor_is_a_no_op() {
        let vfs = FakeVfs::builder().dir("/a").dir("/a/sub").build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.enter().expect("enter with no cursor must not error");
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/a"));
    }

    #[test]
    fn enter_on_a_file_is_a_no_op() {
        let vfs = FakeVfs::builder().dir("/a").file("/a/f.txt", 1).build();
        let mut ws = workspace(vfs, "/a", "/a");
        let file_id = ws
            .column(PaneSide::Left)
            .active()
            .session()
            .id_at(0)
            .expect("f.txt");
        ws.column_mut(PaneSide::Left)
            .active_mut()
            .set_cursor(Some(file_id));

        ws.enter().expect("enter on a file must not error");
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/a"));
    }

    /// Stored zip with one top-level member — fixture bytes drive expected names.
    fn fixture_zip_with_member(member_name: &str, member_bytes: &[u8]) -> Vec<u8> {
        use std::io::{Cursor, Write};
        use zip::write::SimpleFileOptions;
        use zip::{CompressionMethod, ZipWriter};

        let mut cursor = Cursor::new(Vec::new());
        {
            let mut zip = ZipWriter::new(&mut cursor);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            zip.start_file(member_name, opts).expect("start member");
            zip.write_all(member_bytes).expect("write member");
            zip.finish().expect("finish zip");
        }
        cursor.into_inner()
    }

    /// Minimal 7z with one top-level member — fixture bytes drive expected names.
    fn fixture_sevenz_with_member(member_name: &str, member_bytes: &[u8]) -> Vec<u8> {
        use sevenz_rust::{SevenZArchiveEntry, SevenZWriter};
        use std::io::Cursor;

        let mut sz = SevenZWriter::new(Cursor::new(Vec::new())).expect("sevenz writer");
        sz.set_encrypt_header(false);
        let mut entry = SevenZArchiveEntry::new();
        entry.name = member_name.to_owned();
        entry.has_stream = true;
        sz.push_archive_entry(entry, Some(Cursor::new(member_bytes)))
            .expect("push member");
        let cursor = sz.finish().expect("finish 7z");
        let bytes = cursor.into_inner();
        assert_eq!(
            &bytes[..6],
            &[b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C],
            "fixture must start with 7z magic"
        );
        bytes
    }

    fn cursor_to_row_named(ws: &mut Workspace, side: PaneSide, name: &str) {
        let tab = ws.column(side).active();
        let total = tab.session().query_window(0, u32::MAX).total;
        for i in 0..total {
            if let Some(id) = tab.session().id_at(i) {
                if tab.session().entry(id).map(|r| r.name).as_deref() == Some(name) {
                    ws.column_mut(side).active_mut().set_cursor(Some(id));
                    return;
                }
            }
        }
        panic!("no entry named {name:?} in the active view");
    }

    /// True when `path` is an exact mount point (resolve relative is `/`).
    fn is_exact_mount(ws: &Workspace, path: &VPath) -> bool {
        is_exact_mount_point(&ws.mounted_provider(), path)
    }

    /// workspace-session: enter on a valid `.zip` mounts and navigates to it.
    #[test]
    fn enter_archive_zip_navigates_to_root_and_lists_members() {
        let member_name = "readme.txt";
        let member_bytes = b"hello-from-zip";
        let zip_bytes = fixture_zip_with_member(member_name, member_bytes);
        let vfs = FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/backup.zip", zip_bytes)
            .build();
        let mut ws = workspace(vfs, "/data", "/data");
        cursor_to_row_named(&mut ws, PaneSide::Left, "backup.zip");

        ws.enter().expect("enter on valid zip must succeed");
        wait_tab_complete(&ws, PaneSide::Left);

        let tab = ws.column(PaneSide::Left).active();
        assert_eq!(tab.path(), &vp("/data/backup.zip"));
        let names: Vec<String> = tab
            .session()
            .query_window(0, 10)
            .rows
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert_eq!(
            names,
            vec![member_name.to_owned()],
            "listing must show the fixture's top-level member"
        );
        assert!(
            is_exact_mount(&ws, &vp("/data/backup.zip")),
            "archive must be mounted at its absolute VPath"
        );
    }

    /// workspace-session: enter on a valid `.7z` mounts and navigates to it.
    #[test]
    fn enter_archive_sevenz_navigates_to_root_and_lists_members() {
        let member_name = "readme.txt";
        let member_bytes = b"hello-from-7z";
        let sevenz_bytes = fixture_sevenz_with_member(member_name, member_bytes);
        let vfs = FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/bundle.7z", sevenz_bytes)
            .build();
        let mut ws = workspace(vfs, "/data", "/data");
        cursor_to_row_named(&mut ws, PaneSide::Left, "bundle.7z");

        ws.enter().expect("enter on valid 7z must succeed");
        wait_tab_complete(&ws, PaneSide::Left);

        let tab = ws.column(PaneSide::Left).active();
        assert_eq!(tab.path(), &vp("/data/bundle.7z"));
        let names: Vec<String> = tab
            .session()
            .query_window(0, 10)
            .rows
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert_eq!(
            names,
            vec![member_name.to_owned()],
            "listing must show the fixture's top-level member"
        );
        assert!(
            is_exact_mount(&ws, &vp("/data/bundle.7z")),
            "archive must be mounted at its absolute VPath"
        );
    }

    /// workspace-session: bad magic → typed error, path unchanged, no mount.
    #[test]
    fn enter_archive_zip_with_bad_magic_fails_cleanly() {
        let vfs = FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/fake.zip", b"not-a-zip-at-all")
            .build();
        let mut ws = workspace(vfs, "/data", "/data");
        cursor_to_row_named(&mut ws, PaneSide::Left, "fake.zip");

        let err = ws
            .enter()
            .expect_err("enter on bad-magic zip must return a typed error");
        assert!(
            matches!(err, CoreError::Vfs(_)),
            "sniff failure must surface as CoreError::Vfs, got {err:?}"
        );

        assert_eq!(
            ws.column(PaneSide::Left).active().path(),
            &vp("/data"),
            "tab path must be unchanged after sniff failure"
        );
        assert!(
            !is_exact_mount(&ws, &vp("/data/fake.zip")),
            "failed enter must not leave an archive mount registered"
        );
    }

    /// workspace-session: parent from archive root unmounts when unused.
    #[test]
    fn parent_from_archive_root_unmounts_when_unused() {
        let zip_bytes = fixture_zip_with_member("readme.txt", b"hello");
        let vfs = FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/backup.zip", zip_bytes)
            .build();
        let mut ws = workspace(vfs, "/data", "/data");
        cursor_to_row_named(&mut ws, PaneSide::Left, "backup.zip");
        ws.enter().expect("enter zip");
        wait_tab_complete(&ws, PaneSide::Left);
        assert!(is_exact_mount(&ws, &vp("/data/backup.zip")));

        ws.parent().expect("parent out of archive root");
        wait_tab_complete(&ws, PaneSide::Left);

        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/data"));
        assert!(
            !is_exact_mount(&ws, &vp("/data/backup.zip")),
            "unused archive mount must be removed after parent-out"
        );
    }

    /// workspace-session: parent-out keeps the mount while another tab still uses it.
    #[test]
    fn parent_from_archive_root_keeps_mount_when_another_tab_uses_it() {
        let zip_bytes = fixture_zip_with_member("readme.txt", b"hello");
        let vfs = FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/backup.zip", zip_bytes)
            .dir("/other")
            .build();
        let mut ws = workspace(vfs, "/data", "/other");
        cursor_to_row_named(&mut ws, PaneSide::Left, "backup.zip");
        ws.enter().expect("enter zip on left");
        wait_tab_complete(&ws, PaneSide::Left);
        ws.navigate(PaneSide::Right, vp("/data/backup.zip"))
            .expect("right also into archive");
        wait_tab_complete(&ws, PaneSide::Right);

        ws.parent().expect("left parents out");
        wait_tab_complete(&ws, PaneSide::Left);

        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/data"));
        assert_eq!(
            ws.column(PaneSide::Right).active().path(),
            &vp("/data/backup.zip")
        );
        assert!(
            is_exact_mount(&ws, &vp("/data/backup.zip")),
            "mount must remain while right pane cwd is still under it"
        );
    }

    /// workspace-session: nested leave unmounts inner only; outer stays.
    #[test]
    fn nested_archive_leave_keeps_outer_mount() {
        let inner_bytes = fixture_zip_with_member("deep.txt", b"nested-payload");
        let outer_bytes = fixture_zip_with_member("inner.zip", &inner_bytes);
        let vfs = FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/outer.zip", outer_bytes)
            .build();
        let mut ws = workspace(vfs, "/data", "/data");
        cursor_to_row_named(&mut ws, PaneSide::Left, "outer.zip");
        ws.enter().expect("enter outer");
        wait_tab_complete(&ws, PaneSide::Left);
        assert_eq!(
            ws.column(PaneSide::Left).active().path(),
            &vp("/data/outer.zip")
        );
        assert!(is_exact_mount(&ws, &vp("/data/outer.zip")));

        cursor_to_row_named(&mut ws, PaneSide::Left, "inner.zip");
        ws.enter().expect("enter inner");
        wait_tab_complete(&ws, PaneSide::Left);
        assert_eq!(
            ws.column(PaneSide::Left).active().path(),
            &vp("/data/outer.zip/inner.zip")
        );
        assert!(is_exact_mount(&ws, &vp("/data/outer.zip/inner.zip")));
        let names: Vec<String> = ws
            .column(PaneSide::Left)
            .active()
            .session()
            .query_window(0, 10)
            .rows
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert_eq!(names, vec!["deep.txt".to_owned()]);

        ws.parent().expect("leave inner archive root");
        wait_tab_complete(&ws, PaneSide::Left);

        assert_eq!(
            ws.column(PaneSide::Left).active().path(),
            &vp("/data/outer.zip")
        );
        assert!(
            !is_exact_mount(&ws, &vp("/data/outer.zip/inner.zip")),
            "inner mount must unmount when unused"
        );
        assert!(
            is_exact_mount(&ws, &vp("/data/outer.zip")),
            "outer mount must remain after nested leave"
        );
    }

    /// Nested enter then leave both levels: both mounts gone at the end.
    #[test]
    fn nested_archive_parent_out_of_outer_unmounts_outer() {
        let inner_bytes = fixture_zip_with_member("deep.txt", b"nested-payload");
        let outer_bytes = fixture_zip_with_member("inner.zip", &inner_bytes);
        let vfs = FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/outer.zip", outer_bytes)
            .build();
        let mut ws = workspace(vfs, "/data", "/data");
        cursor_to_row_named(&mut ws, PaneSide::Left, "outer.zip");
        ws.enter().expect("enter outer");
        wait_tab_complete(&ws, PaneSide::Left);
        cursor_to_row_named(&mut ws, PaneSide::Left, "inner.zip");
        ws.enter().expect("enter inner");
        wait_tab_complete(&ws, PaneSide::Left);

        ws.parent().expect("leave inner");
        wait_tab_complete(&ws, PaneSide::Left);
        ws.parent().expect("leave outer");
        wait_tab_complete(&ws, PaneSide::Left);

        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/data"));
        assert!(!is_exact_mount(&ws, &vp("/data/outer.zip/inner.zip")));
        assert!(!is_exact_mount(&ws, &vp("/data/outer.zip")));
    }

    /// workspace-session: open-in-other-pane mounts when source cursor is on archive.
    #[test]
    fn open_in_other_pane_enters_archive_under_source_cursor() {
        let member_name = "inside.txt";
        let zip_bytes = fixture_zip_with_member(member_name, b"payload");
        let vfs = FakeVfs::builder()
            .dir("/data")
            .file_with_content("/data/backup.zip", zip_bytes)
            .dir("/other")
            .build();
        let mut ws = workspace(vfs, "/data", "/other");
        cursor_to_row_named(&mut ws, PaneSide::Left, "backup.zip");

        ws.open_in_other_pane(PaneSide::Right)
            .expect("open-in-other-pane on zip must succeed");
        wait_tab_complete(&ws, PaneSide::Right);

        assert_eq!(
            ws.column(PaneSide::Left).active().path(),
            &vp("/data"),
            "source pane must stay put"
        );
        assert_eq!(
            ws.column(PaneSide::Right).active().path(),
            &vp("/data/backup.zip")
        );
        let names: Vec<String> = ws
            .column(PaneSide::Right)
            .active()
            .session()
            .query_window(0, 10)
            .rows
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert_eq!(names, vec![member_name.to_owned()]);
    }

    #[test]
    fn open_in_other_pane_uses_the_source_side_cursor_and_targets_the_named_pane() {
        let vfs = FakeVfs::builder().dir("/a").dir("/a/sub").dir("/b").build();
        let mut ws = workspace(vfs, "/a", "/b");
        let sub_id = ws
            .column(PaneSide::Left)
            .active()
            .session()
            .id_at(0)
            .expect("sub at index 0");
        ws.column_mut(PaneSide::Left)
            .active_mut()
            .set_cursor(Some(sub_id));

        // target_side = Right => source = Right.other() = Left.
        ws.open_in_other_pane(PaneSide::Right)
            .expect("must succeed");
        assert_eq!(
            ws.column(PaneSide::Right).active().path(),
            &vp("/a/sub"),
            "the right pane must open the LEFT pane's cursor target"
        );
        assert_eq!(
            ws.column(PaneSide::Left).active().path(),
            &vp("/a"),
            "the source pane itself must be untouched"
        );
    }

    #[test]
    fn history_back_returns_to_the_previous_directory_with_forward_populated() {
        let vfs = FakeVfs::builder().dir("/a").dir("/b").build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.navigate(PaneSide::Left, vp("/b"))
            .expect("navigate to /b");
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/b"));

        ws.history_back().expect("history back must succeed");
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/a"));
        assert_eq!(
            ws.column(PaneSide::Left).active().history().forward(),
            &[vp("/b")]
        );
    }

    #[test]
    fn navigating_after_going_back_clears_the_forward_stack() {
        let vfs = FakeVfs::builder().dir("/a").dir("/b").dir("/c").build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.navigate(PaneSide::Left, vp("/b"))
            .expect("navigate to /b");
        ws.history_back().expect("back to /a");
        assert!(!ws
            .column(PaneSide::Left)
            .active()
            .history()
            .forward()
            .is_empty());

        ws.navigate(PaneSide::Left, vp("/c"))
            .expect("navigate to /c");
        assert!(
            ws.column(PaneSide::Left)
                .active()
                .history()
                .forward()
                .is_empty(),
            "a fresh navigation after going back must clear the forward stack"
        );
    }

    #[test]
    fn history_back_and_forward_are_no_ops_on_empty_stacks() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.history_back()
            .expect("back on empty stack must not error");
        ws.history_forward()
            .expect("forward on empty stack must not error");
        assert_eq!(ws.column(PaneSide::Left).active().path(), &vp("/a"));
    }

    #[test]
    fn quick_filter_narrows_the_active_tabs_window_without_replacing_the_session() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .file("/a/keep.txt", 1)
            .file("/a/skip.txt", 1)
            .build();
        let mut ws = workspace(vfs, "/a", "/a");
        let generation_before = ws.column(PaneSide::Left).active().session().generation();

        ws.quick_filter("keep").expect("quick filter must succeed");

        let tab = ws.column(PaneSide::Left).active();
        assert!(
            tab.session().generation() > generation_before,
            "set_filter must still bump generation"
        );
        let window = tab.session().query_window(0, 10);
        assert_eq!(window.total, 1);
        assert_eq!(window.rows[0].name, "keep.txt");
    }

    #[test]
    fn set_sort_re_orders_the_active_tabs_window() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .file("/a/aaa.txt", 5)
            .file("/a/zzz.txt", 500)
            .build();
        let mut ws = workspace(vfs, "/a", "/a");
        ws.set_sort(SortKey::Size, SortDirection::Desc);

        let names: Vec<String> = ws
            .column(PaneSide::Left)
            .active()
            .session()
            .query_window(0, 10)
            .rows
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert_eq!(names, vec!["zzz.txt".to_owned(), "aaa.txt".to_owned()]);
    }

    /// `view.sort`'s handler-facing entry point: an explicit direction is
    /// absolute and must really reorder the window — asserting the row
    /// order itself, not merely that the call returned `Ok`.
    #[test]
    fn apply_sort_with_explicit_direction_reorders_the_window() {
        let vfs = FakeVfs::builder()
            .dir("/a")
            .file("/a/aaa.txt", 5)
            .file("/a/zzz.txt", 500)
            .build();
        let mut ws = workspace(vfs, "/a", "/a");

        ws.apply_sort(helm_api::SortKey::Size, Some(helm_api::SortDirection::Desc))
            .expect("apply_sort must succeed");

        let names: Vec<String> = ws
            .column(PaneSide::Left)
            .active()
            .session()
            .query_window(0, 10)
            .rows
            .into_iter()
            .map(|r| r.name)
            .collect();
        assert_eq!(names, vec!["zzz.txt".to_owned(), "aaa.txt".to_owned()]);
    }

    #[test]
    fn apply_sort_without_direction_defaults_ascending_on_a_new_key() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");

        ws.apply_sort(helm_api::SortKey::Size, None)
            .expect("apply_sort must succeed");

        assert_eq!(
            ws.column(PaneSide::Left).active().session().sort(),
            (SortKey::Size, SortDirection::Asc)
        );
    }

    /// TC's "click the same column header again to reverse" behavior.
    #[test]
    fn apply_sort_without_direction_toggles_on_a_repeated_key() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");

        ws.apply_sort(helm_api::SortKey::Size, None)
            .expect("first sort");
        assert_eq!(
            ws.column(PaneSide::Left).active().session().sort().1,
            SortDirection::Asc
        );

        ws.apply_sort(helm_api::SortKey::Size, None)
            .expect("second sort");
        assert_eq!(
            ws.column(PaneSide::Left).active().session().sort().1,
            SortDirection::Desc,
            "repeating the same key with no explicit direction must toggle"
        );

        ws.apply_sort(helm_api::SortKey::Size, None)
            .expect("third sort");
        assert_eq!(
            ws.column(PaneSide::Left).active().session().sort().1,
            SortDirection::Asc,
            "toggling twice must return to ascending"
        );
    }

    #[test]
    fn apply_sort_without_direction_on_a_different_key_resets_to_ascending() {
        let vfs = FakeVfs::builder().dir("/a").build();
        let mut ws = workspace(vfs, "/a", "/a");

        ws.apply_sort(helm_api::SortKey::Size, None)
            .expect("first sort");
        ws.apply_sort(helm_api::SortKey::Size, None)
            .expect("toggled to desc");
        assert_eq!(
            ws.column(PaneSide::Left).active().session().sort(),
            (SortKey::Size, SortDirection::Desc)
        );

        ws.apply_sort(helm_api::SortKey::Mtime, None)
            .expect("switch to a new key");
        assert_eq!(
            ws.column(PaneSide::Left).active().session().sort(),
            (SortKey::Mtime, SortDirection::Asc),
            "a genuinely new key must not inherit the old key's toggled direction"
        );
    }
}
