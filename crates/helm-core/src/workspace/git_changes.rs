use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

use helm_vfs::{VPath, VfsProvider};

use helm_api::{GitChangeRow, GitChangesPage, QueryResult};
use helm_vcs::{Page, Scans};

use super::{history::HistoryMode, Workspace};
use crate::{command::PaneSide, CoreError, Result};

#[derive(Default)]
pub(super) struct GitChanges {
    scans: Scans,
    view: Option<View>,
    generation: u64,
}

struct View {
    side: PaneSide,
    origin: helm_api::TabId,
    mount: VPath,
    provider: Arc<dyn VfsProvider + Send + Sync>,
    root: Root,
}

enum Root {
    Finding(Discovery),
    Ready(PathBuf),
    Unavailable(String),
}

struct Discovery {
    receive: Receiver<std::io::Result<PathBuf>>,
    cancel: Arc<AtomicBool>,
}

impl Drop for Discovery {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

fn refused(reason: impl Into<String>) -> CoreError {
    CoreError::InvalidArguments {
        id: "git.changes".into(),
        message: reason.into(),
    }
}

impl Workspace {
    fn git_enabled(&mut self) -> bool {
        let enabled = self
            .settings_store()
            .and_then(|store| store.load().ok())
            .is_some_and(|settings| settings.vcs.git);
        if !enabled && self.git_changes.view.take().is_some() {
            self.git_changes.scans = Scans::default();
        }
        enabled
    }

    pub(crate) fn git_settings(&mut self) -> QueryResult {
        QueryResult::GitSettings {
            enabled: self.git_enabled(),
            installed: helm_vcs::installed(),
        }
    }

    pub(crate) fn set_git_enabled(&mut self, enabled: bool) -> Result<()> {
        {
            let _guard = self.favorite_health.settings_gate.try_lock().map_err(|_| {
                CoreError::SettingsIo("another settings update is in progress".into())
            })?;
            let store = crate::dispatch::settings_store(self)?;
            let mut settings = store.load()?;
            if enabled && !helm_vcs::installed() {
                return Err(refused("Git is unavailable"));
            }
            settings.vcs.git = enabled;
            store.save(&settings)?;
        }
        if !enabled {
            self.git_enabled();
        }
        Ok(())
    }

    pub(crate) fn open_git_changes(&mut self, side: PaneSide) -> Result<()> {
        if !self.git_enabled() {
            return Err(refused("Git integration is disabled"));
        }
        self.start_git_discovery(side)
    }

    fn start_git_discovery(&mut self, side: PaneSide) -> Result<()> {
        let tab = self.column(side).active().file()?;
        let origin = tab.id();
        let path = tab.path();
        let (provider, relative) = self.mounts.resolve(path)?;
        let mount = VPath::from_segments(
            path.segments()[..path.segments().len() - relative.segments().len()].to_vec(),
        );
        let root = match provider.to_os_path(&relative) {
            Ok(directory) => {
                let (send, receive) = mpsc::channel();
                let cancel = Arc::new(AtomicBool::new(false));
                let worker_cancel = Arc::clone(&cancel);
                match std::thread::Builder::new()
                    .name("helm-git-discover".into())
                    .spawn(move || {
                        let _ = send.send(helm_vcs::discover(&directory, &worker_cancel));
                    }) {
                    Ok(_) => Root::Finding(Discovery { receive, cancel }),
                    Err(error) => Root::Unavailable(error.to_string()),
                }
            }
            Err(error) => Root::Unavailable(error.to_string()),
        };
        self.git_changes.generation += 1;
        self.git_changes.view = Some(View {
            side,
            origin,
            mount,
            provider,
            root,
        });
        Ok(())
    }

    pub(crate) fn refresh_git_changes(&mut self) -> Result<()> {
        if !self.git_enabled() {
            return Err(refused("Git integration is disabled"));
        }
        let view = self
            .git_changes
            .view
            .as_ref()
            .ok_or_else(|| refused("Open Git Changes first"))?;
        if let Root::Ready(root) = &view.root {
            self.git_changes.generation += 1;
            self.git_changes.scans.request(root, true);
            Ok(())
        } else if matches!(view.root, Root::Finding(_)) {
            Ok(())
        } else {
            self.start_git_discovery(view.side)
        }
    }

    pub(crate) fn git_changes_page(&mut self, offset: usize, limit: usize) -> GitChangesPage {
        if !self.git_enabled() {
            return GitChangesPage::Disabled;
        }
        let Some(view) = self.git_changes.view.as_mut() else {
            return GitChangesPage::Closed;
        };
        if let Root::Finding(discovery) = &view.root {
            match discovery.receive.try_recv() {
                Ok(Ok(root)) => {
                    self.git_changes.scans.request(&root, false);
                    view.root = Root::Ready(root);
                }
                Ok(Err(error)) => view.root = Root::Unavailable(error.to_string()),
                Err(mpsc::TryRecvError::Disconnected) => {
                    view.root = Root::Unavailable("Git discovery stopped".into());
                }
                Err(mpsc::TryRecvError::Empty) => return GitChangesPage::Pending,
            }
        }
        match &view.root {
            Root::Finding(_) => GitChangesPage::Pending,
            Root::Unavailable(error) => GitChangesPage::Unavailable(error.clone()),
            Root::Ready(root) => match self.git_changes.scans.page(root, offset, limit.min(250)) {
                Page::Pending => GitChangesPage::Pending,
                Page::Unavailable(error) => GitChangesPage::Unavailable(error.to_owned()),
                Page::Ready {
                    branch,
                    total,
                    rows,
                    refreshing,
                    error,
                } => GitChangesPage::Ready {
                    branch: branch.map(str::to_owned),
                    generation: if refreshing {
                        0
                    } else {
                        self.git_changes.generation
                    },
                    refreshing,
                    error: error.map(str::to_owned),
                    total,
                    rows: rows
                        .iter()
                        .map(|row| GitChangeRow {
                            path: row.path.to_string_lossy().into_owned(),
                            original: row
                                .original
                                .as_ref()
                                .map(|path| path.to_string_lossy().into_owned()),
                            staged: char::from(row.markers[0]),
                            unstaged: char::from(row.markers[1]),
                            conflict: row.conflict,
                            can_jump: row.can_jump,
                        })
                        .collect(),
                },
            },
        }
    }

    pub(crate) fn jump_git_change(&mut self, generation: u64, index: usize) -> Result<()> {
        if !self.git_enabled() {
            return Err(refused("Git integration is disabled"));
        }
        if generation == 0 || generation != self.git_changes.generation {
            return Err(refused("Git changes have been refreshed"));
        }
        let Some(View {
            side,
            origin,
            mount,
            provider,
            root: Root::Ready(root),
        }) = self.git_changes.view.as_ref()
        else {
            return Err(refused("Git changes are unavailable"));
        };
        let side = *side;
        if self.column(side).active().file()?.id() != *origin {
            return Err(refused("The original pane tab is no longer active"));
        }
        let Page::Ready {
            rows,
            refreshing: false,
            ..
        } = self.git_changes.scans.page(root, index, 1)
        else {
            return Err(refused("Git changes are unavailable"));
        };
        let row = rows
            .first()
            .ok_or_else(|| refused("Git change is out of range"))?;
        if !row.can_jump {
            return Err(refused(
                "Git did not provide a native filename for this change",
            ));
        }
        let path = root.join(&row.path);
        let relative_file = provider.native_path_to_relative(&path)?;
        let metadata = provider
            .metadata_no_follow(&relative_file)
            .map_err(|_| refused("The changed path no longer exists"))?;
        let parent = path
            .parent()
            .ok_or_else(|| refused("The changed path has no parent"))?;
        let relative = provider.native_path_to_relative(parent)?;
        let target = VPath::from_segments(
            mount
                .segments()
                .iter()
                .chain(relative.segments())
                .cloned()
                .collect(),
        );
        let leaf = path
            .file_name()
            .ok_or_else(|| refused("The changed path has no name"))?;
        let tab_index = self.column(side).active_index();
        self.navigate_tab(side, tab_index, target, HistoryMode::Push)?;
        let tab_index = self.column(side).active_index();
        if metadata.is_hidden {
            self.column(side)
                .active()
                .file()?
                .session()
                .set_show_hidden(true);
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let tab = self
                .column_mut(side)
                .tab_mut(tab_index)
                .ok_or_else(|| refused("Pane is unavailable"))?;
            let complete = tab.file()?.session().is_complete();
            if tab.file_mut()?.set_cursor_to_native_name(leaf) {
                self.sync_quick_view();
                return Ok(());
            }
            if complete || std::time::Instant::now() >= deadline {
                return Err(refused("The changed path could not be selected"));
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}
