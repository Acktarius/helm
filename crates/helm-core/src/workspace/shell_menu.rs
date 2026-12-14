//! Eligibility and exact-path capture for the native OS shell context menu
//! (`Query::ShellMenuRoute` / `Query::FolderShellMenuRoute`).
//!
//! Mirrors [`super::file_properties`]: core decides all-or-nothing from the
//! captured entries' OS paths and the platform's validation rules without
//! opening anything, mutating any file, or holding a UI lock over COM calls.

use std::path::PathBuf;
use std::sync::Arc;

use helm_api::{
    FileExport, FileSource, FolderTarget, ShellMenuRoute, ShellMenuRouteKind, ShellMenuTargetKind,
};
use helm_platform::shell_menu::{
    OsShellMenu, ShellMenuError, ShellMenuRequest, ShellMenuService, Support,
};

use crate::Result;

use super::Workspace;

/// Prefix for every refusal reason when the native shell menu cannot open.
pub(crate) const UNAVAILABLE_REASON: &str = "Windows Explorer menu unavailable for these items";

/// Default production shell menu service for new workspaces.
pub(super) fn default_shell_menu() -> Arc<dyn ShellMenuService> {
    Arc::new(OsShellMenu)
}

fn unavailable(target_kind: ShellMenuTargetKind, detail: impl std::fmt::Display) -> ShellMenuRoute {
    ShellMenuRoute {
        route: ShellMenuRouteKind::Unavailable,
        target_kind,
        reason: Some(format!("{UNAVAILABLE_REASON}: {detail}")),
        paths: Vec::new(),
    }
}

impl Workspace {
    /// Replace the native shell menu service (tests inject
    /// [`helm_platform::shell_menu::FakeShellMenu`]).
    pub fn set_shell_menu(&mut self, service: Arc<dyn ShellMenuService>) {
        self.shell_menu = service;
    }

    /// Borrow the workspace native shell menu service.
    pub fn shell_menu(&self) -> &dyn ShellMenuService {
        self.shell_menu.as_ref()
    }

    /// Decide whether the native OS shell context menu can open for `source`'s
    /// chosen set, and return exact normalized OS paths when eligible.
    ///
    /// All-or-nothing: if any chosen entry lacks an OS path (archive member,
    /// SFTP/remote entry, Trash), exceeds the item cap, spans multiple folders,
    /// or cannot be represented safely for Windows Shell parsing, returns
    /// [`ShellMenuRouteKind::Unavailable`] with a clear reason and empty paths.
    pub fn shell_menu_route(
        &self,
        source: FileSource,
        probe_support: bool,
    ) -> Result<ShellMenuRoute> {
        let capture = self.export_files(
            source.source_id,
            source.pane,
            source.tab,
            source.generation,
            source.fallback_index,
            false,
        )?;
        Ok(self.shell_menu_route_for_capture(&capture, ShellMenuTargetKind::Items, probe_support))
    }

    /// Decide the native OS shell context menu route for a background menu's
    /// captured folder itself.
    pub fn folder_shell_menu_route(
        &self,
        folder: &FolderTarget,
        probe_support: bool,
    ) -> Result<ShellMenuRoute> {
        let capture = self.export_folder(folder)?;
        Ok(self.shell_menu_route_for_capture(
            &capture,
            ShellMenuTargetKind::FolderBackground,
            probe_support,
        ))
    }

    fn shell_menu_route_for_capture(
        &self,
        capture: &FileExport,
        target_kind: ShellMenuTargetKind,
        probe_support: bool,
    ) -> ShellMenuRoute {
        if let Err(err) = ShellMenuRequest::check_count(capture.entries.len()) {
            return unavailable(target_kind, err);
        }
        let mut paths = Vec::with_capacity(capture.entries.len());
        for entry in &capture.entries {
            match &entry.os_path {
                Some(path) => paths.push(PathBuf::from(path)),
                None => {
                    return unavailable(
                        target_kind,
                        format!("{} has no OS path Explorer can open", entry.name),
                    );
                }
            }
        }
        if probe_support {
            if let Support::Unavailable(reason) = self.shell_menu.support() {
                return unavailable(target_kind, reason);
            }
        }
        let request = match target_kind {
            ShellMenuTargetKind::Items => ShellMenuRequest::items(paths),
            ShellMenuTargetKind::FolderBackground => match paths.into_iter().next() {
                Some(path) => ShellMenuRequest::folder_background(path),
                None => Err(ShellMenuError::Refused(
                    "no folder is captured for the system menu".to_owned(),
                )),
            },
        };
        let request = match request {
            Ok(req) => req,
            Err(err) => return unavailable(target_kind, err),
        };
        let mut exact = Vec::with_capacity(request.paths().len());
        for path in request.paths() {
            match path.to_str() {
                Some(text) => exact.push(text.to_owned()),
                None => {
                    return unavailable(
                        target_kind,
                        format!("{} has no exactly representable OS path", path.display()),
                    );
                }
            }
        }
        ShellMenuRoute {
            route: ShellMenuRouteKind::System,
            target_kind,
            reason: None,
            paths: exact,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use helm_api::PaneSide;
    use helm_platform::shell_menu::FakeShellMenu;
    use helm_testkit::FakeVfs;
    use helm_vfs::{LocalProvider, MountTable, VPath};

    fn local_workspace(dir: &std::path::Path) -> Workspace {
        let mut mounts = MountTable::new();
        mounts.mount(
            VPath::from_segments(Vec::new()),
            Arc::new(LocalProvider::new(dir.to_path_buf())),
        );
        let root = VPath::from_segments(Vec::new());
        let ws = Workspace::new(mounts, root.clone(), root).expect("new workspace");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            let complete = ws
                .column(PaneSide::Left)
                .active()
                .file()
                .expect("file tab")
                .session()
                .is_complete();
            if complete {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        ws
    }

    #[test]
    fn local_file_routes_to_system_when_available_and_unavailable_when_unsupported() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("alpha.txt"), b"hi").expect("write");
        let mut ws = local_workspace(dir.path());
        ws.set_shell_menu(Arc::new(FakeShellMenu::available()));
        let tab = ws.column(PaneSide::Left).active().id();
        let win = ws.query_list_window(tab, 0, 10).expect("window");
        let file_idx = win
            .rows
            .iter()
            .position(|r| r.name == "alpha.txt")
            .expect("alpha.txt row") as u64;
        let source = FileSource {
            source_id: win.source_id,
            pane: PaneSide::Left,
            tab,
            generation: win.generation,
            fallback_index: Some(file_idx),
        };

        let route = ws
            .shell_menu_route(source.clone(), true)
            .expect("route succeeds");
        assert_eq!(route.route, ShellMenuRouteKind::System);
        assert_eq!(route.target_kind, ShellMenuTargetKind::Items);
        assert_eq!(route.paths.len(), 1);
        assert!(route.reason.is_none());

        ws.set_shell_menu(Arc::new(FakeShellMenu::unavailable("Linux seat")));
        let refused = ws.shell_menu_route(source, true).expect("route succeeds");
        assert_eq!(refused.route, ShellMenuRouteKind::Unavailable);
        assert!(refused.paths.is_empty());
        assert!(refused
            .reason
            .as_deref()
            .is_some_and(|r| r.contains("Linux seat")));
    }

    #[test]
    fn virtual_vfs_entries_return_unavailable_with_entry_name() {
        let vfs = FakeVfs::builder()
            .dir("/work")
            .file("/work/doc.txt", 4)
            .build();
        let mut mounts = MountTable::new();
        mounts.mount(VPath::from_segments(Vec::new()), Arc::new(vfs));
        let root = VPath::parse("/work").expect("vpath");
        let mut ws = Workspace::new(mounts, root.clone(), root).expect("new");
        ws.set_shell_menu(Arc::new(FakeShellMenu::available()));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            if ws
                .column(PaneSide::Left)
                .active()
                .file()
                .expect("file")
                .session()
                .is_complete()
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let tab = ws.column(PaneSide::Left).active().id();
        let win = ws.query_list_window(tab, 0, 10).expect("window");
        let idx = win
            .rows
            .iter()
            .position(|r| r.name == "doc.txt")
            .expect("doc.txt") as u64;
        let source = FileSource {
            source_id: win.source_id,
            pane: PaneSide::Left,
            tab,
            generation: win.generation,
            fallback_index: Some(idx),
        };
        let route = ws.shell_menu_route(source, false).expect("route");
        assert_eq!(route.route, ShellMenuRouteKind::Unavailable);
        assert!(route.paths.is_empty());
        assert!(route
            .reason
            .as_deref()
            .is_some_and(|r| r.contains("doc.txt")));
    }
}
