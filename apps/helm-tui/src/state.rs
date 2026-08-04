//! The TUI shell's single piece of state: one [`Workspace`], registry, and keymap.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use helm_core::{
    build_registry, default_keymap_with_terminal_and_user_overrides, EventSubscription, Keymap,
    KeymapSources, Registry, Workspace,
};
use helm_vfs::{MountTable, VPath};

use crate::error::ShellError;
use crate::queue_dir::prepare_queue_dir;

/// Everything the TUI owns, behind one lock.
pub struct ShellState {
    inner: Mutex<Inner>,
    queue_dir: Option<PathBuf>,
    queue_error: Option<String>,
    /// Actionable reason a configured keymap layer could not be loaded.
    ///
    /// Non-fatal, same as the queue: the TUI still starts, on the shipped
    /// default bindings. Making it fatal instead — which is what
    /// propagating the composition error did — meant a typo in one of
    /// `settings.toml`'s enumerated fields stopped the TUI from starting at
    /// all, with no way to fix it from inside the app.
    keymap_error: Option<String>,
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

        // `KeymapSources::default()` — the platform default `settings.toml`
        // and `keymap.toml` — because unlike `helm-desktop` this shell has
        // no config-path policy of its own to inject. That is a deliberate
        // `None` at the call site rather than a hidden default inside the
        // composition: if the TUI ever grows one, this is the line that
        // changes.
        let composed = default_keymap_with_terminal_and_user_overrides(KeymapSources::default())
            .map_err(|err| ShellError::Startup(err.to_string()))?;
        let keymap_error = if composed.errors.is_empty() {
            None
        } else {
            let joined = composed
                .errors
                .iter()
                .map(std::string::ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ");
            eprintln!("helm-tui: keymap: {joined}");
            Some(joined)
        };

        Ok(Self {
            inner: Mutex::new(Inner {
                workspace,
                registry: build_registry().map_err(|err| ShellError::Startup(err.to_string()))?,
                keymap: composed.keymap,
            }),
            queue_dir,
            queue_error,
            keymap_error,
        })
    }

    pub fn queue_dir(&self) -> Option<&Path> {
        self.queue_dir.as_deref()
    }

    pub fn queue_error(&self) -> Option<&str> {
        self.queue_error.as_deref()
    }

    /// Actionable reason a configured keymap layer was skipped at open, if
    /// any — the shipped default bindings are in force and this names the
    /// file to fix.
    pub fn keymap_error(&self) -> Option<&str> {
        self.keymap_error.as_deref()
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
