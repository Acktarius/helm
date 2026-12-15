//! Read-only Git revision mounts, route opening, picker query, and write refusal.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use helm_api::{GitRevisionRef, GitRevisionRefKind, GitRevisionsAnswer, MAX_GIT_REVISION_REFS};
use helm_vcs::revision::{list_revisions, GitRevisionProvider, RevisionRefKind};
use helm_vfs::{MountedProvider, ProviderKind, VPath, VfsName};

use crate::command::PaneSide;
use crate::error::{CoreError, Result};
use crate::session::ListingSession;

use super::history::HistoryMode;
use super::tab::{Tab, TabId, TabRevision};
use super::{open_resolved_session, open_session, side_label, EventBus, Workspace};

/// Maximum concurrently mounted Git revision providers (and therefore maximum
/// long-lived `git cat-file --batch` processes) per workspace.
pub const MAX_OPEN_REVISION_MOUNTS: usize = 16;

const REVISION_MOUNT_PREFIX: &str = "git-revision";

#[derive(Debug, Clone)]
struct MountedRevision {
    mount_point: VPath,
    repo_root: PathBuf,
    commit_oid: String,
}

#[derive(Default)]
pub(super) struct GitRevisionMounts {
    mounts: Vec<MountedRevision>,
    next_id: u64,
}

impl GitRevisionMounts {
    fn find(&self, repo_root: &Path, commit_oid: &str) -> Option<VPath> {
        self.mounts
            .iter()
            .find(|m| m.repo_root == repo_root && m.commit_oid == commit_oid)
            .map(|m| m.mount_point.clone())
    }

    fn allocate_mount_point(&mut self) -> VPath {
        self.next_id = self.next_id.saturating_add(1);
        VPath::from_segments(vec![
            VfsName::from(REVISION_MOUNT_PREFIX),
            VfsName::from(self.next_id.to_string()),
        ])
    }

    fn record(&mut self, mount_point: VPath, repo_root: PathBuf, commit_oid: String) {
        self.mounts.push(MountedRevision {
            mount_point,
            repo_root,
            commit_oid,
        });
    }

    fn len(&self) -> usize {
        self.mounts.len()
    }

    fn retain_referenced(
        &mut self,
        referenced: &std::collections::HashSet<VPath>,
        mounts: &MountedProvider,
    ) {
        self.mounts.retain(|entry| {
            if referenced.contains(&entry.mount_point) {
                true
            } else {
                mounts.unmount(&entry.mount_point);
                false
            }
        });
    }
}

pub(super) fn join_relative_path(mount_point: &VPath, relative_path: &str) -> VPath {
    let mut path = mount_point.clone();
    for segment in relative_path
        .split('/')
        .filter(|part| !part.is_empty() && *part != "." && *part != "..")
    {
        path.push(VfsName::from(segment));
    }
    path
}

pub(super) fn relative_path_from_mount(mount_point: &VPath, path: &VPath) -> String {
    let prefix_len = mount_point.segments().len();
    if path.segments().len() <= prefix_len {
        return String::new();
    }
    path.segments()[prefix_len..]
        .iter()
        .map(VfsName::display)
        .collect::<Vec<_>>()
        .join("/")
}

fn revision_refused(message: impl Into<String>) -> CoreError {
    CoreError::InvalidArguments {
        id: "git.open_revision".into(),
        message: message.into(),
    }
}

fn map_ref_kind(kind: RevisionRefKind) -> GitRevisionRefKind {
    match kind {
        RevisionRefKind::Branch => GitRevisionRefKind::Branch,
        RevisionRefKind::Tag => GitRevisionRefKind::Tag,
        RevisionRefKind::RemoteBranch => GitRevisionRefKind::RemoteBranch,
        RevisionRefKind::Commit => GitRevisionRefKind::Commit,
    }
}

impl Workspace {
    /// Refuse any write targeting a read-only Git revision mount immediately
    /// with a clear read-only reason before any confirmation prompt or job submission.
    pub(crate) fn refuse_git_revision_write(&self, path: &VPath, op: &str) -> Result<()> {
        if self
            .mounts
            .provider_kind_at(path)
            .is_ok_and(|kind| kind == ProviderKind::GitRevision)
        {
            return Err(CoreError::InvalidArguments {
                id: op.into(),
                message: "Git revision folders are read-only and cannot be modified.".into(),
            });
        }
        Ok(())
    }

    /// Refuse any operation job that would mutate a read-only Git revision mount.
    pub(crate) fn refuse_git_revision_job(&self, request: &helm_ops::JobRequest) -> Result<()> {
        use helm_ops::JobRequest;
        match request {
            JobRequest::Copy { destination, .. }
            | JobRequest::CopyTo {
                target: destination,
                ..
            } => self.refuse_git_revision_write(destination, "file.copy"),
            JobRequest::Move {
                sources,
                destination,
            } => {
                self.refuse_git_revision_write(destination, "file.move")?;
                for src in sources {
                    self.refuse_git_revision_write(src, "file.move")?;
                }
                Ok(())
            }
            JobRequest::MoveTo { source, target } => {
                self.refuse_git_revision_write(target, "file.move")?;
                self.refuse_git_revision_write(source, "file.move")
            }
            JobRequest::TransferChildren {
                operation,
                parent,
                destination,
                ..
            } => {
                self.refuse_git_revision_write(destination, "file.copy")?;
                if matches!(operation, helm_api::TransferOperation::Move) {
                    self.refuse_git_revision_write(parent, "file.move")?;
                }
                Ok(())
            }
            JobRequest::TransferPairs { op, pairs } => {
                for (src, dst) in pairs {
                    self.refuse_git_revision_write(dst, "file.copy")?;
                    if matches!(op, helm_api::TransferOperation::Move) {
                        self.refuse_git_revision_write(src, "file.move")?;
                    }
                }
                Ok(())
            }
            JobRequest::Delete { targets, .. } => {
                for target in targets {
                    self.refuse_git_revision_write(target, "file.delete_permanent")?;
                }
                Ok(())
            }
            JobRequest::Trash { targets } => {
                for target in targets {
                    self.refuse_git_revision_write(target, "file.trash")?;
                }
                Ok(())
            }
            JobRequest::Rename { from, to } => {
                self.refuse_git_revision_write(from, "file.rename")?;
                self.refuse_git_revision_write(to, "file.rename")
            }
            JobRequest::MultiRename { pairs } => {
                for (from, to) in pairs {
                    self.refuse_git_revision_write(from, "file.rename")?;
                    self.refuse_git_revision_write(to, "file.rename")?;
                }
                Ok(())
            }
            JobRequest::Mkdir { path } | JobRequest::MkdirAll { path, .. } => {
                self.refuse_git_revision_write(path, "file.mkdir")
            }
            JobRequest::CreateFile { path } => self.refuse_git_revision_write(path, "file.create"),
            JobRequest::PublishLocalFile { target, .. } => {
                self.refuse_git_revision_write(target, "file.edit")
            }
            JobRequest::CreateLinks { pairs, .. } => {
                for (link, _) in pairs {
                    self.refuse_git_revision_write(link, "file.create_link")?;
                }
                Ok(())
            }
            _ => {
                if let Some(dest) = request.transfer_destination() {
                    self.refuse_git_revision_write(dest, "file.write")?;
                }
                Ok(())
            }
        }
    }

    /// Number of currently mounted Git revision providers in this workspace.
    #[cfg(test)]
    pub(crate) fn mounted_git_revision_count(&self) -> usize {
        self.git_revisions.len()
    }

    /// Unmount any Git revision provider no longer referenced by any open tab,
    /// closing its long-lived `git cat-file --batch` worker immediately.
    pub(super) fn prune_unused_git_revisions(&mut self) {
        if self.git_revisions.len() == 0 {
            return;
        }
        let mut referenced = std::collections::HashSet::new();
        for side in [PaneSide::Left, PaneSide::Right] {
            for tab in self.column(side).tabs() {
                if let Some(rev) = tab.git_revision() {
                    referenced.insert(rev.mount_point.clone());
                }
            }
        }
        self.git_revisions
            .retain_referenced(&referenced, &self.mounts);
    }

    fn active_git_worktree_and_relative(&self) -> Result<(PathBuf, String)> {
        let active_tab = self.column(self.active_side).active();
        if let Some(rev) = active_tab.git_revision() {
            let rel = active_tab
                .file()
                .map(|file| relative_path_from_mount(&rev.mount_point, file.path()))
                .unwrap_or_default();
            return Ok((PathBuf::from(&rev.repo_root), rel));
        }
        let path = self.active_tab_path()?;
        let (provider, relative) = self.mounts.resolve(&path)?;
        let os_dir = provider.to_os_path(&relative).map_err(|_| {
            revision_refused("Open a local Git repository folder before opening a revision.")
        })?;
        let cancel = AtomicBool::new(false);
        let repo_root = helm_vcs::discover(&os_dir, &cancel)
            .map_err(|_| revision_refused("The active folder is not inside a Git repository."))?;
        let canonical_dir = std::fs::canonicalize(&os_dir).unwrap_or(os_dir);
        let rel = canonical_dir
            .strip_prefix(&repo_root)
            .ok()
            .map(|p| {
                p.components()
                    .filter_map(|c| match c {
                        std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .unwrap_or_default();
        Ok((repo_root, rel))
    }

    /// List selectable branches, tags, remote branches, and recent commits for
    /// the active pane's Git repository.
    pub fn query_git_revisions(&self) -> GitRevisionsAnswer {
        if !self.git_changes.enabled {
            return GitRevisionsAnswer::Disabled;
        }
        let (repo_root, _) = match self.active_git_worktree_and_relative() {
            Ok(found) => found,
            Err(err) => return GitRevisionsAnswer::Unavailable(err.to_string()),
        };
        let cancel = AtomicBool::new(false);
        match list_revisions(&repo_root, MAX_GIT_REVISION_REFS, &cancel) {
            Ok(refs) => GitRevisionsAnswer::Ready {
                repo_root: repo_root.to_string_lossy().into_owned(),
                refs: refs
                    .into_iter()
                    .map(|r| GitRevisionRef {
                        kind: map_ref_kind(r.kind),
                        name: r.name,
                        oid: r.oid,
                        short_oid: r.short_oid,
                        summary: r.summary,
                    })
                    .collect(),
            },
            Err(err) => GitRevisionsAnswer::Unavailable(err.to_string()),
        }
    }

    /// Resolve `rev` (branch, tag, or commit) to a fixed commit and open it as a
    /// read-only folder in `target_side` (defaulting to the opposite pane), at
    /// the same relative folder when it exists in that revision or root otherwise.
    pub fn open_git_revision(&mut self, rev: &str, target_side: Option<PaneSide>) -> Result<()> {
        if !self.git_enabled() {
            return Err(revision_refused("Git integration is disabled."));
        }
        let (repo_root, relative_path) = self.active_git_worktree_and_relative()?;
        let cancel = AtomicBool::new(false);
        let provider = GitRevisionProvider::open_ref(&repo_root, rev, &cancel)
            .map_err(|err| revision_refused(err.to_string()))?;
        let side = target_side.unwrap_or_else(|| self.active_side.other());
        let index = self.column(side).active_index();
        self.install_git_revision_provider(side, index, provider, &relative_path, HistoryMode::Push)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn navigate_git_revision_route(
        &mut self,
        side: PaneSide,
        index: usize,
        repo_root: &str,
        commit_oid: &str,
        requested_ref: &str,
        relative_path: &str,
        mode: HistoryMode,
    ) -> Result<()> {
        let cancel = AtomicBool::new(false);
        let provider = GitRevisionProvider::open_commit(
            Path::new(repo_root),
            commit_oid,
            requested_ref,
            &cancel,
        )
        .map_err(|err| revision_refused(err.to_string()))?;
        self.install_git_revision_provider(side, index, provider, relative_path, mode)
    }

    fn install_git_revision_provider(
        &mut self,
        side: PaneSide,
        index: usize,
        provider: GitRevisionProvider,
        relative_path: &str,
        mode: HistoryMode,
    ) -> Result<()> {
        let resolved = provider.resolved().clone();
        let effective_rel = if !relative_path.is_empty() && provider.has_directory(relative_path) {
            relative_path
        } else {
            ""
        };
        let mount_point = self.mount_git_revision_provider(provider)?;
        let target = join_relative_path(&mount_point, effective_rel);

        let count = self.column(side).tabs().len();
        let tab_ref = self
            .column(side)
            .tab(index)
            .ok_or(CoreError::TabIndexOutOfRange {
                side: side_label(side),
                index,
                count,
            })?;
        let id = tab_ref.id();
        let (sort, filter, show_hidden) = tab_ref
            .file()
            .map(|file| {
                (
                    file.session().sort(),
                    file.session().filter(),
                    file.session().show_hidden(),
                )
            })
            .unwrap_or((
                (
                    crate::listing::SortKey::Name,
                    crate::listing::SortDirection::Asc,
                ),
                None,
                false,
            ));

        let locations = self.cached_drive_locations();
        let session = open_session(&self.mounts, &target, &self.clock, &locations)?;
        self.bus.spawn_pump(side, id, session.events());
        session.set_sort(sort.0, sort.1);
        if let Some(pattern) = filter {
            session.set_filter(&pattern);
        }
        session.set_show_hidden(show_hidden);
        let has_parent = super::navigation::parent_target_of(&self.mounts, &target).is_some();

        self.before_favorite_health_route_change(id);
        self.unregister_tab_usage(id);
        let tab = self
            .column_mut(side)
            .tab_mut(index)
            .ok_or(CoreError::TabIndexOutOfRange {
                side: side_label(side),
                index,
                count,
            })?;
        tab.apply_navigation(target.clone(), session, mode);
        tab.set_git_revision(Some(TabRevision {
            mount_point,
            repo_root: resolved.repo_root.to_string_lossy().into_owned(),
            commit_oid: resolved.commit_oid,
            short_oid: resolved.short_oid,
            requested_ref: resolved.requested_ref,
        }));
        tab.set_has_parent(has_parent);
        self.size_jobs.remove(&id);
        self.prune_unused_git_revisions();
        self.mark_session_dirty();
        self.sync_quick_view();
        Ok(())
    }

    fn mount_git_revision_provider(&mut self, provider: GitRevisionProvider) -> Result<VPath> {
        let resolved = provider.resolved().clone();
        if let Some(existing) = self
            .git_revisions
            .find(&resolved.repo_root, &resolved.commit_oid)
        {
            return Ok(existing);
        }
        self.prune_unused_git_revisions();
        if self.git_revisions.len() >= MAX_OPEN_REVISION_MOUNTS {
            return Err(revision_refused(format!(
                "At most {MAX_OPEN_REVISION_MOUNTS} Git revisions can be open at once. Close a revision tab first."
            )));
        }
        let mount_point = self.git_revisions.allocate_mount_point();
        self.mounts.mount(mount_point.clone(), Arc::new(provider));
        self.git_revisions
            .record(mount_point.clone(), resolved.repo_root, resolved.commit_oid);
        Ok(mount_point)
    }
}

/// Restore a saved `PaneRoute::GitRevision` tab pinned to its exact `commit_oid`
/// (without re-resolving `requested_ref`).
#[allow(clippy::too_many_arguments)]
pub(super) fn restore_git_revision_tab(
    mounts: &MountedProvider,
    git_revisions: &mut GitRevisionMounts,
    bus: &EventBus,
    clock: &Arc<dyn crate::clock::Clock>,
    side: PaneSide,
    id: TabId,
    repo_root: &str,
    commit_oid: &str,
    requested_ref: &str,
    relative_path: &str,
) -> std::result::Result<Tab, String> {
    let cancel = AtomicBool::new(false);
    let provider =
        GitRevisionProvider::open_commit(Path::new(repo_root), commit_oid, requested_ref, &cancel)
            .map_err(|err| err.to_string())?;
    let resolved = provider.resolved().clone();
    let effective_rel = if !relative_path.is_empty() && provider.has_directory(relative_path) {
        relative_path
    } else {
        ""
    };
    let mount_point =
        if let Some(existing) = git_revisions.find(&resolved.repo_root, &resolved.commit_oid) {
            existing
        } else {
            if git_revisions.len() >= MAX_OPEN_REVISION_MOUNTS {
                return Err(format!(
                    "exceeded max open Git revision mounts ({MAX_OPEN_REVISION_MOUNTS})"
                ));
            }
            let point = git_revisions.allocate_mount_point();
            mounts.mount(point.clone(), Arc::new(provider));
            git_revisions.record(
                point.clone(),
                resolved.repo_root.clone(),
                resolved.commit_oid.clone(),
            );
            point
        };
    let target = join_relative_path(&mount_point, effective_rel);
    let (resolved_provider, provider_relative) =
        mounts.resolve(&target).map_err(|err| err.to_string())?;
    let policy = crate::ListingBudgets::default()
        .for_class(crate::listing_deadline::ListingBudgetClass::Local);
    let session: ListingSession =
        open_resolved_session(resolved_provider, provider_relative, clock, policy)
            .map_err(|err| err.to_string())?;
    bus.spawn_pump(side, id, session.events());
    let has_parent = super::navigation::parent_target_of(mounts, &target).is_some();
    let mut tab = Tab::new(id, target, session);
    tab.set_git_revision(Some(TabRevision {
        mount_point,
        repo_root: resolved.repo_root.to_string_lossy().into_owned(),
        commit_oid: resolved.commit_oid,
        short_oid: resolved.short_oid,
        requested_ref: resolved.requested_ref,
    }));
    tab.set_has_parent(has_parent);
    Ok(tab)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use helm_api::{GitRevisionsAnswer, PaneRoute, ProviderKind};
    use helm_vfs::{MountTable, VPath};

    use crate::command::PaneSide;
    use crate::workspace::compare_dirs::COMPARE_NEEDS_SYNC_NOTICE;
    use crate::workspace::Workspace;
    use crate::SessionStore;

    struct TempGitRepo {
        root: PathBuf,
    }

    impl TempGitRepo {
        fn new() -> Option<Self> {
            if !helm_vcs::installed() {
                return None;
            }
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let root = std::env::temp_dir().join(format!(
                "helm-core-git-rev-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            let repo = Self { root };
            repo.git(&["init", "-q"]);
            Some(repo)
        }

        fn git(&self, args: &[&str]) -> String {
            let out = Command::new(if cfg!(windows) { "git.exe" } else { "git" })
                .current_dir(&self.root)
                .args([
                    "-c",
                    "user.name=Tester",
                    "-c",
                    "user.email=tester@example.invalid",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(args)
                .output()
                .expect("run git");
            assert!(
                out.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        }

        fn write(&self, rel: &str, body: &str) {
            let path = self.root.join(rel);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::write(path, body).unwrap();
        }
    }

    impl Drop for TempGitRepo {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn wait_ready(ws: &Workspace, side: PaneSide) -> helm_api::WindowResult {
        let tab = ws.column(side).active();
        let file = tab.file().expect("file tab");
        for _ in 0..200 {
            let w = file.session().query_window(0, 200);
            if w.complete {
                return w;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        file.session().query_window(0, 200)
    }

    #[test]
    fn opens_tag_at_same_relative_folder_or_root_and_pins_moved_branch() {
        let Some(repo) = TempGitRepo::new() else {
            return;
        };
        repo.write("same.txt", "unchanged\n");
        repo.write("sub/file.txt", "v1\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "v1"]);
        let v1_oid = repo.git(&["rev-parse", "HEAD"]);
        repo.git(&["tag", "v1"]);
        repo.git(&["checkout", "-qb", "moving"]);

        repo.write("sub/file.txt", "v2\n");
        repo.write("only_v2/new.txt", "new\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "v2"]);

        let sub_vpath = VPath::from_os_path(&repo.root.join("sub")).unwrap();
        let root_vpath = VPath::from_os_path(&repo.root).unwrap();
        let mut ws = Workspace::new(MountTable::platform_local(), sub_vpath, root_vpath).unwrap();
        ws.set_settings_store(crate::SettingsStore::at(
            repo.root.join(".git/helm-test-settings.toml"),
        ));
        ws.set_git_enabled(true).unwrap();

        // Open tag v1 from nested folder `sub`: opposite pane lands in `sub` at v1.
        ws.open_git_revision("v1", None).unwrap();
        let right_route = ws.column(PaneSide::Right).active().route();
        match right_route {
            PaneRoute::GitRevision {
                commit_oid,
                requested_ref,
                relative_path,
                ..
            } => {
                assert_eq!(commit_oid, v1_oid);
                assert_eq!(requested_ref, "v1");
                assert_eq!(relative_path, "sub");
            }
            other => panic!("expected GitRevision route, got {other:?}"),
        }
        let chrome = ws
            .pane_chrome(ws.column(PaneSide::Right).active().id())
            .unwrap();
        assert_eq!(chrome.provider_kind, ProviderKind::GitRevision);
        assert!(chrome.provider_label.contains("v1"));
        assert!(chrome.provider_label.contains(&v1_oid[..8]));
        assert_eq!(
            chrome.git_revision.as_ref().map(|h| h.read_only),
            Some(true)
        );
        let right_win = wait_ready(&ws, PaneSide::Right);
        assert!(right_win
            .rows
            .iter()
            .any(|r| r.name == "file.txt" && r.mtime.is_none() && r.content_identity.is_some()));

        // From `only_v2` (absent in v1), opening v1 falls back to root.
        let only_v2_vpath = VPath::from_os_path(&repo.root.join("only_v2")).unwrap();
        ws.navigate(PaneSide::Left, only_v2_vpath).unwrap();
        ws.open_git_revision("v1", None).unwrap();
        match ws.column(PaneSide::Right).active().route() {
            PaneRoute::GitRevision { relative_path, .. } => assert_eq!(relative_path, ""),
            other => panic!("expected root fallback, got {other:?}"),
        }

        // Open `moving` branch, then advance `moving` with a new commit; pane stays pinned.
        let v2_oid = repo.git(&["rev-parse", "moving"]);
        ws.open_git_revision("moving", None).unwrap();
        repo.write("after_open.txt", "later\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "v3"]);
        assert_ne!(repo.git(&["rev-parse", "moving"]), v2_oid);
        match ws.column(PaneSide::Right).active().route() {
            PaneRoute::GitRevision { commit_oid, .. } => assert_eq!(commit_oid, v2_oid),
            other => panic!("expected pinned commit, got {other:?}"),
        }

        // query_git_revisions lists v1 and moving.
        match ws.query_git_revisions() {
            GitRevisionsAnswer::Ready { refs, .. } => {
                assert!(refs.iter().any(|r| r.name == "v1"));
                assert!(refs.iter().any(|r| r.name == "moving"));
            }
            other => panic!("expected GitRevisions Ready, got {other:?}"),
        }

        // Navigating away from the revision route unmounts it immediately.
        let local_root = VPath::from_os_path(&repo.root).unwrap();
        ws.navigate(PaneSide::Right, local_root).unwrap();
        assert_eq!(ws.mounted_git_revision_count(), 0);
    }

    #[test]
    fn session_restore_reopens_exact_pinned_commit_after_branch_moves() {
        let Some(repo) = TempGitRepo::new() else {
            return;
        };
        repo.write("a.txt", "first\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "first"]);
        repo.git(&["checkout", "-qb", "pinned-branch"]);
        let first_oid = repo.git(&["rev-parse", "HEAD"]);

        let root_vpath = VPath::from_os_path(&repo.root).unwrap();
        let store_path = repo.root.join(".git/helm-test-session.toml");
        let mut ws = Workspace::open_from_session(
            MountTable::platform_local(),
            SessionStore::at(store_path.clone()),
            root_vpath.clone(),
        )
        .unwrap();
        ws.set_settings_store(crate::SettingsStore::at(
            repo.root.join(".git/helm-test-settings.toml"),
        ));
        ws.set_git_enabled(true).unwrap();
        ws.open_git_revision("pinned-branch", None).unwrap();
        ws.flush_session().unwrap();

        // Advance the branch while Helm is closed.
        repo.write("a.txt", "second\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "second"]);
        assert_ne!(repo.git(&["rev-parse", "pinned-branch"]), first_oid);

        let restored = Workspace::open_from_session(
            MountTable::platform_local(),
            SessionStore::at(store_path),
            root_vpath,
        )
        .unwrap();
        match restored.column(PaneSide::Right).active().route() {
            PaneRoute::GitRevision {
                commit_oid,
                requested_ref,
                ..
            } => {
                assert_eq!(commit_oid, first_oid);
                assert_eq!(requested_ref, "pinned-branch");
            }
            other => panic!("expected restored GitRevision route, got {other:?}"),
        }
    }

    #[test]
    fn compare_dirs_uses_content_identity_between_revisions_and_warns_against_disk() {
        let Some(repo) = TempGitRepo::new() else {
            return;
        };
        repo.write("same.txt", "identical\n");
        repo.write("changed.txt", "old\n");
        repo.write("only_v1.txt", "one\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "v1"]);
        repo.git(&["tag", "v1"]);

        repo.write("changed.txt", "new\n");
        repo.write("only_v2.txt", "two\n");
        fs::remove_file(repo.root.join("only_v1.txt")).unwrap();
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-qm", "v2"]);
        repo.git(&["tag", "v2"]);

        let root_vpath = VPath::from_os_path(&repo.root).unwrap();
        let mut ws =
            Workspace::new(MountTable::platform_local(), root_vpath.clone(), root_vpath).unwrap();
        ws.set_settings_store(crate::SettingsStore::at(
            repo.root.join(".git/helm-test-settings.toml"),
        ));
        ws.set_git_enabled(true).unwrap();

        // Open v1 on left, v2 on right.
        ws.open_git_revision("v1", Some(PaneSide::Left)).unwrap();
        ws.open_git_revision("v2", Some(PaneSide::Right)).unwrap();
        let _ = wait_ready(&ws, PaneSide::Left);
        let _ = wait_ready(&ws, PaneSide::Right);

        ws.compare_directories(2).unwrap();
        assert_eq!(ws.last_compare_notice(), None);

        let left_rows = ws
            .column(PaneSide::Left)
            .active()
            .file()
            .unwrap()
            .query_window(0, 50);
        let right_rows = ws
            .column(PaneSide::Right)
            .active()
            .file()
            .unwrap()
            .query_window(0, 50);
        let selected_names = |win: &helm_api::WindowResult| -> Vec<String> {
            let mut names: Vec<_> = win
                .rows
                .iter()
                .filter(|r| r.selected)
                .map(|r| r.name.clone())
                .collect();
            names.sort();
            names
        };
        assert_eq!(
            selected_names(&left_rows),
            vec!["changed.txt".to_owned(), "only_v1.txt".to_owned()]
        );
        assert_eq!(
            selected_names(&right_rows),
            vec!["changed.txt".to_owned(), "only_v2.txt".to_owned()]
        );

        // Now compare v1 (left) against local disk folder (right): only unique marked + notice.
        let disk_vpath = VPath::from_os_path(&repo.root).unwrap();
        ws.navigate(PaneSide::Right, disk_vpath).unwrap();
        let _ = wait_ready(&ws, PaneSide::Right);

        ws.compare_directories(2).unwrap();
        assert_eq!(ws.last_compare_notice(), Some(COMPARE_NEEDS_SYNC_NOTICE));
        let left_vs_disk = ws
            .column(PaneSide::Left)
            .active()
            .file()
            .unwrap()
            .query_window(0, 50);
        let right_vs_disk = ws
            .column(PaneSide::Right)
            .active()
            .file()
            .unwrap()
            .query_window(0, 50);
        assert_eq!(
            selected_names(&left_vs_disk),
            vec!["only_v1.txt".to_owned()]
        );
        assert_eq!(
            selected_names(&right_vs_disk),
            vec!["only_v2.txt".to_owned()]
        );

        // Writes targeting the revision pane are refused with a read-only reason.
        let rev_path = ws
            .column(PaneSide::Left)
            .active()
            .file()
            .unwrap()
            .path()
            .clone();
        let err = ws
            .refuse_git_revision_write(&rev_path, "file.copy")
            .unwrap_err();
        assert!(err.to_string().to_lowercase().contains("read-only"));
    }

    #[test]
    fn edit_is_refused_read_only_and_back_history_remounts_pruned_revision() {
        let Some(repo) = TempGitRepo::new() else {
            return;
        };
        repo.write("doc.txt", "v1\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "v1"]);
        let v1_oid = repo.git(&["rev-parse", "HEAD"]);
        repo.git(&["tag", "v1"]);

        let root_vpath = VPath::from_os_path(&repo.root).unwrap();
        let mut ws = Workspace::new(
            MountTable::platform_local(),
            root_vpath.clone(),
            root_vpath.clone(),
        )
        .unwrap();
        ws.set_settings_store(crate::SettingsStore::at(
            repo.root.join(".git/helm-test-settings.toml"),
        ));
        ws.set_git_enabled(true).unwrap();

        ws.open_git_revision("v1", Some(PaneSide::Right)).unwrap();
        let _ = wait_ready(&ws, PaneSide::Right);
        let mut file_in_rev = ws
            .column(PaneSide::Right)
            .active()
            .file()
            .unwrap()
            .path()
            .clone();
        file_in_rev.push(helm_vfs::VfsName::from("doc.txt"));

        // F4 edit on a Git revision file must refuse with a read-only reason.
        let edit_err = ws.edit_file(Some(file_in_rev)).unwrap_err();
        assert!(
            edit_err.to_string().to_lowercase().contains("read-only"),
            "expected read-only refusal from edit_file, got {edit_err}"
        );

        // Navigating away unmounts the revision; Back history re-mounts the exact commit.
        ws.set_active_side(PaneSide::Right);
        ws.navigate(PaneSide::Right, root_vpath).unwrap();
        assert_eq!(ws.mounted_git_revision_count(), 0);
        ws.history_back().unwrap();
        assert_eq!(ws.mounted_git_revision_count(), 1);
        match ws.column(PaneSide::Right).active().route() {
            PaneRoute::GitRevision { commit_oid, .. } => assert_eq!(commit_oid, v1_oid),
            other => panic!("expected remounted GitRevision route, got {other:?}"),
        }
    }
}
