//! The TUI shell's single piece of state: one [`Workspace`], registry, and keymap.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use helm_core::{
    build_registry, default_keymap_with_terminal, EventSubscription, Keymap, Registry, Workspace,
};
use helm_vfs::{MountTable, VPath};

use crate::error::ShellError;
use crate::queue_dir::prepare_queue_dir;

/// Everything the TUI owns, behind one lock.
pub struct ShellState {
    inner: Mutex<Inner>,
    queue_dir: Option<PathBuf>,
    queue_error: Option<String>,
}

struct Inner {
    workspace: Workspace,
    registry: Registry<Workspace>,
    keymap: Keymap,
}

impl ShellState {
    /// Open a workspace with both panes rooted at `root`.
    ///
    /// Resolves and prepares the durable queue directory, then opens and attaches
    /// one operation engine. Failure there does **not** abort startup.
    pub fn open(root: &Path) -> Result<Self, ShellError> {
        let canonical = std::fs::canonicalize(root)
            .map_err(|err| ShellError::Startup(format!("{}: {err}", root.display())))?;
        let vpath = VPath::from_os_path(&canonical)
            .map_err(|err| ShellError::Startup(format!("{}: {err}", canonical.display())))?;
        let mut workspace = Workspace::new(MountTable::platform_local(), vpath.clone(), vpath)
            .map_err(|err| ShellError::Startup(err.to_string()))?;

        let (queue_dir, queue_error) = match prepare_queue_dir() {
            Ok(dir) => match attach_queue_engine(&mut workspace, &dir) {
                Ok(()) => (Some(dir), None),
                Err(reason) => (Some(dir), Some(reason)),
            },
            Err(reason) => (None, Some(reason)),
        };

        Ok(Self {
            inner: Mutex::new(Inner {
                workspace,
                registry: build_registry().map_err(|err| ShellError::Startup(err.to_string()))?,
                keymap: default_keymap_with_terminal()
                    .map_err(|err| ShellError::Startup(err.to_string()))?,
            }),
            queue_dir,
            queue_error,
        })
    }

    pub fn queue_dir(&self) -> Option<&Path> {
        self.queue_dir.as_deref()
    }

    pub fn queue_error(&self) -> Option<&str> {
        self.queue_error.as_deref()
    }

    pub fn writes_available(&self) -> bool {
        self.with_workspace(|ws, _, _| ws.engine().is_some())
    }

    pub fn with_workspace_mut<T>(
        &self,
        f: impl FnOnce(&mut Workspace, &Registry<Workspace>) -> T,
    ) -> T {
        let mut inner = lock(&self.inner);
        let Inner {
            workspace,
            registry,
            ..
        } = &mut *inner;
        f(workspace, registry)
    }

    pub fn with_workspace<T>(
        &self,
        f: impl FnOnce(&mut Workspace, &Registry<Workspace>, &Keymap) -> T,
    ) -> T {
        let mut inner = lock(&self.inner);
        let Inner {
            workspace,
            registry,
            keymap,
        } = &mut *inner;
        f(workspace, registry, keymap)
    }

    pub fn subscribe(&self) -> EventSubscription {
        lock(&self.inner).workspace.subscribe()
    }
}

fn attach_queue_engine(workspace: &mut Workspace, dir: &Path) -> Result<(), String> {
    let journal =
        helm_ops::Journal::open(dir.join("queue.jsonl")).map_err(|err| err.to_string())?;
    let provider = workspace.vfs_provider();
    let sink = workspace.job_event_sink();
    let engine = helm_ops::Engine::open(provider, journal, sink).map_err(|err| err.to_string())?;
    workspace.attach_engine(Arc::new(engine));
    Ok(())
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
