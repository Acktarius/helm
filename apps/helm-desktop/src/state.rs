//! The shell's single piece of state: one [`Workspace`], plus the registry
//! and keymap every dispatch needs.
//!
//! One workspace, held here, reached only through `helm-api`. The rendering
//! layer keeps scroll offset and viewport geometry and nothing else — cursor,
//! selection, sort, filter, tabs and history all live below this line.
//!
//! That is not tidiness. Two sources of truth for a selection is a display bug
//! that becomes a delete aimed at the wrong file once write commands reach the
//! attached operation engine.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use helm_core::{build_registry, default_keymap, EventSubscription, Keymap, Registry, Workspace};
use helm_vfs::{MountTable, VPath};

use crate::error::ShellError;
use crate::queue_dir::prepare_queue_dir;
use crate::settings_file::resolve_settings_store;

/// Everything the shell owns, behind one lock.
///
/// A `Mutex` rather than finer-grained locking because Tauri hands commands
/// to a thread pool and `handle_command` takes `&mut Workspace`: the lock is
/// the thing that makes concurrent IPC calls safe, and the critical sections
/// are a query or a command against in-memory state, never I/O — enumeration
/// already runs on `helm-core`'s own workers.
pub struct ShellState {
    inner: Mutex<Inner>,
    /// Resolved queue directory after a successful prepare, if any.
    queue_dir: Option<PathBuf>,
    /// Actionable reason the queue could not be resolved, prepared, or attached.
    ///
    /// Non-fatal: the navigation shell still opens. Write commands stay
    /// unavailable until an engine is attached.
    queue_error: Option<String>,
    /// Actionable reason the settings store could not be resolved.
    ///
    /// Non-fatal, same as the queue: the shell still opens, and settings
    /// commands fail closed with the typed "no settings store configured"
    /// refusal rather than a false success.
    settings_error: Option<String>,
}

struct Inner {
    workspace: Workspace,
    registry: Registry<Workspace>,
    keymap: Keymap,
}

impl ShellState {
    /// Open a workspace with both panes rooted at `root`.
    ///
    /// Both panes start at the same directory because [`Workspace`] has no
    /// single-pane constructor — "exactly two columns" is a workspace-session
    /// invariant, not a default. A user moving one pane elsewhere is an
    /// ordinary navigation command afterwards.
    ///
    /// Also resolves and prepares the durable queue directory, then opens and
    /// attaches one operation engine. Failure there does **not** abort
    /// startup: [`Self::queue_error`] carries the reason, navigation stays up,
    /// and write commands stay unavailable (typed `NoEngine`, not false success).
    ///
    /// [`helm_ops::Engine::open`] recovers the journal; this path does **not**
    /// call `resume_recovered` — show-and-wait until the user acts.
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

        let settings_error = match resolve_settings_store() {
            Ok(store) => {
                workspace.set_settings_store(store);
                None
            }
            Err(reason) => Some(reason),
        };

        Ok(Self {
            inner: Mutex::new(Inner {
                workspace,
                registry: build_registry().map_err(|err| ShellError::Startup(err.to_string()))?,
                keymap: default_keymap().map_err(|err| ShellError::Startup(err.to_string()))?,
            }),
            queue_dir,
            queue_error,
            settings_error,
        })
    }

    /// The durable queue directory prepared at open, if preparation succeeded.
    pub fn queue_dir(&self) -> Option<&Path> {
        self.queue_dir.as_deref()
    }

    /// Actionable queue-location failure from open, if any.
    pub fn queue_error(&self) -> Option<&str> {
        self.queue_error.as_deref()
    }

    /// Actionable settings-resolution failure from open, if any.
    pub fn settings_error(&self) -> Option<&str> {
        self.settings_error.as_deref()
    }

    /// Whether the shell claims file / job commands are available.
    ///
    /// True only when an operation engine is attached to the workspace.
    pub fn writes_available(&self) -> bool {
        self.with_workspace(|ws, _, _| ws.engine().is_some())
    }

    /// Run `f` against the workspace mutably — the command path.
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

    /// Run `f` against the workspace — the query path.
    ///
    /// Takes `&mut Workspace` because [`helm_core::handle_query`] may apply
    /// settled session basename rebinds for [`helm_api::Query::Session`].
    /// The shell mutex already serializes access.
    pub fn with_workspace<T>(
        &self,
        f: impl FnOnce(&mut Workspace, &Registry<Workspace>, &Keymap) -> T,
    ) -> T {
        let mut inner = lock(&self.inner);
        f(&mut inner.workspace, &inner.registry, &inner.keymap)
    }

    /// Take an owned subscription to core's event stream.
    ///
    /// This replaces `drain_events`, and the deletion is the point. That
    /// method existed because `Workspace::events()` handed back a borrowed,
    /// non-`Sync` receiver: a thread could not hold it and wait, so the pump
    /// woke on a 16 ms interval and drained whatever had arrived. Its own doc
    /// comment said it was a workaround and that closing the API gap would
    /// delete it — FINDING-2, closed.
    ///
    /// The subscription owns its receiver half and moves to the pump thread,
    /// which blocks there. Nothing polls, and no lock is held while waiting.
    ///
    /// Not stored on `ShellState`: a `Receiver` is not `Sync`, which is the
    /// type system saying the same thing the design does — the handle belongs
    /// to the one thread that reads it, not to shared state.
    pub fn subscribe(&self) -> EventSubscription {
        lock(&self.inner).workspace.subscribe()
    }
}

/// Open the durable journal at `dir`, build one engine, attach it.
///
/// Matches `helm-cli`'s `open_engine`: [`Workspace::vfs_provider`] so the
/// engine shares the workspace mount table (task 1.4), and
/// [`Workspace::job_event_sink`] so `JobUpdated` reaches the existing pump.
fn attach_queue_engine(workspace: &mut Workspace, dir: &Path) -> Result<(), String> {
    let journal =
        helm_ops::Journal::open(dir.join("queue.jsonl")).map_err(|err| err.to_string())?;
    let provider = workspace.vfs_provider();
    let sink = workspace.job_event_sink();
    let engine = helm_ops::Engine::open(provider, journal, sink).map_err(|err| err.to_string())?;
    workspace.attach_engine(Arc::new(engine));
    Ok(())
}

/// Lock, recovering from a poisoned mutex rather than propagating a panic.
///
/// A panic in one IPC call must not wedge the whole window: the user would
/// see a frozen file manager with no error, which is the same failure profile
/// as the blank WebKitGTK window this shell already works around.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use helm_api::{Query, QueryResult};

    fn workspace_at(dir: &Path) -> ShellState {
        ShellState::open(dir).expect("workspace must open")
    }

    /// The shell opens against a real directory and both panes see it.
    #[test]
    fn opening_gives_two_panes_over_the_requested_root() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("a.txt"), b"a").expect("write");
        let state = workspace_at(dir.path());

        let snapshot = state.with_workspace(|ws, reg, km| {
            helm_core::handle_query(Some(ws), reg, km, Query::Workspace).expect("query")
        });
        match snapshot {
            QueryResult::Workspace(ws) => {
                // The type itself carries exactly two columns — that is the
                // workspace-session invariant, not something to count. What
                // is worth asserting is that both opened live tabs.
                assert!(!ws.left.tabs.is_empty(), "the left pane opens with a tab");
                assert!(!ws.right.tabs.is_empty(), "the right pane opens with a tab");
                assert!(
                    ws.left.tabs.iter().any(|tab| tab.tab == ws.left.active_tab),
                    "the active tab must be one of the pane's own tabs"
                );
            }
            other => panic!("expected a workspace snapshot, got {other:?}"),
        }
    }

    /// A path that is not there fails at startup with the path in the
    /// message, rather than opening an empty window the user cannot explain.
    #[test]
    fn opening_a_missing_root_fails_naming_it() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("no-such-dir");
        let err = match ShellState::open(&missing) {
            Err(err) => err,
            Ok(_) => panic!("opening a missing root must fail"),
        };
        assert!(
            err.to_string().contains("no-such-dir"),
            "the error must name the path, got {err}"
        );
    }

    /// phase-7-ux-polish task 2.2: the shell wires a settings store at open
    /// (path from `HELM_SETTINGS_FILE`, else the platform data dir), so
    /// `Query::Settings` / `Command::UpdateSettings` work through the shell's
    /// production entry point (the bridge) — and the update's domain side
    /// effect lands in the override file, never the real data dir.
    #[test]
    fn settings_round_trip_through_the_shell_state() {
        use crate::settings_file::{ENV_LOCK, SETTINGS_FILE_ENV};

        let _guard = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("a.txt"), b"a").expect("write");
        let settings_dir = tempfile::tempdir().expect("settings dir");
        let settings_file = settings_dir.path().join("settings.toml");
        let previous = std::env::var_os(SETTINGS_FILE_ENV);
        std::env::set_var(SETTINGS_FILE_ENV, &settings_file);

        let state = workspace_at(dir.path());

        let snapshot = crate::bridge::ask(&state, Query::Settings)
            .expect("settings query must succeed once the shell wires the store");
        match snapshot {
            QueryResult::Settings(settings) => {
                assert_eq!(settings.ui.theme, helm_api::ThemeChoice::System);
                assert!(!settings.ui.first_run_seen);
            }
            other => panic!("expected a settings snapshot, got {other:?}"),
        }

        crate::bridge::dispatch(
            &state,
            helm_api::Command::UpdateSettings {
                theme: Some("dark".to_owned()),
                first_run_seen: None,
            },
        )
        .expect("settings update must succeed");

        // The domain side effect: the update landed in the override file.
        let body = std::fs::read_to_string(&settings_file).expect("settings file written");
        assert!(
            body.contains("theme = \"dark\""),
            "settings.toml must carry the updated theme, got: {body}"
        );

        let snapshot = crate::bridge::ask(&state, Query::Settings).expect("re-query");
        match snapshot {
            QueryResult::Settings(settings) => {
                assert_eq!(settings.ui.theme, helm_api::ThemeChoice::Dark);
            }
            other => panic!("expected a settings snapshot, got {other:?}"),
        }

        match previous {
            Some(value) => std::env::set_var(SETTINGS_FILE_ENV, value),
            None => std::env::remove_var(SETTINGS_FILE_ENV),
        }
    }
}
