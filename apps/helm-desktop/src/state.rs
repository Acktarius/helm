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
use crate::session_file::resolve_session_store;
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
    /// Actionable reason the session store path could not be resolved.
    ///
    /// Non-fatal: the shell still opens on the launch root. Distinct from
    /// [`Self::session_load_error`], which records a corrupt/unsupported
    /// session.toml after a successful path resolve.
    session_error: Option<String>,
    /// Soft-fail reason from loading an existing session.toml at open
    /// (corrupt TOML / unsupported version). Missing file is not an error.
    session_load_error: Option<String>,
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
    ///
    /// Also resolves and attaches the session store (`HELM_SESSION_FILE` or
    /// `data_dir()/session.toml`). A missing file opens both panes on the
    /// launch root (not VFS `/`); an existing file restores via
    /// [`Workspace::open_from_session`]. Resolve failure is non-fatal
    /// ([`Self::session_error`]); corrupt TOML soft-fails to defaults
    /// ([`Self::session_load_error`]). Shutdown flush is
    /// [`Drop`](ShellState#impl-Drop) → [`Workspace::flush_session`] when a
    /// store is attached (errors are logged, not swallowed silently).
    pub fn open(root: &Path) -> Result<Self, ShellError> {
        let canonical = std::fs::canonicalize(root)
            .map_err(|err| ShellError::Startup(format!("{}: {err}", root.display())))?;
        let vpath = VPath::from_os_path(&canonical)
            .map_err(|err| ShellError::Startup(format!("{}: {err}", canonical.display())))?;

        let (mut workspace, session_error, session_load_error) = match resolve_session_store() {
            Ok(store) => {
                if store.path().is_file() {
                    let ws = Workspace::open_from_session(
                        MountTable::platform_local(),
                        store,
                        vpath.clone(),
                    )
                    .map_err(|err| ShellError::Startup(err.to_string()))?;
                    let load_err = ws.session_load_error().map(str::to_owned);
                    (ws, None, load_err)
                } else {
                    let mut ws = Workspace::new(
                        MountTable::platform_local(),
                        vpath.clone(),
                        vpath.clone(),
                    )
                    .map_err(|err| ShellError::Startup(err.to_string()))?;
                    ws.set_session_store(store);
                    (ws, None, None)
                }
            }
            Err(reason) => {
                let ws = Workspace::new(MountTable::platform_local(), vpath.clone(), vpath.clone())
                    .map_err(|err| ShellError::Startup(err.to_string()))?;
                (ws, Some(reason), None)
            }
        };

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
            session_error,
            session_load_error,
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

    /// Actionable session-path resolution failure from open, if any.
    pub fn session_error(&self) -> Option<&str> {
        self.session_error.as_deref()
    }

    /// Soft-fail reason from loading session.toml at open (corrupt /
    /// unsupported version). Missing file is not recorded here.
    pub fn session_load_error(&self) -> Option<&str> {
        self.session_load_error.as_deref()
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
        let Inner {
            workspace,
            registry,
            keymap,
        } = &mut *inner;
        f(workspace, registry, keymap)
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

impl Drop for ShellState {
    /// Flush the attached session store on shutdown.
    ///
    /// [`Workspace`]'s own `Drop` also flushes when dirty, but swallows I/O
    /// errors. The shell logs failures here so a failed last-write is visible
    /// (mirroring the CLI end-of-workspace flush contract).
    fn drop(&mut self) {
        let mut inner = lock(&self.inner);
        if inner.workspace.session_store().is_none() {
            return;
        }
        if let Err(err) = inner.workspace.flush_session() {
            eprintln!("helm-desktop: session flush on shutdown failed: {err}");
        }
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
        use crate::session_file::{ENV_LOCK, SESSION_FILE_ENV};

        // Isolate from the developer's real data_dir/session.toml so unrelated
        // tests keep both panes on the launch root. `try_lock`: settings tests
        // already hold ENV_LOCK when they call this helper — re-locking would
        // deadlock.
        let owned_guard = match ENV_LOCK.try_lock() {
            Ok(guard) => Some(guard),
            Err(std::sync::TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        };
        let previous = std::env::var_os(SESSION_FILE_ENV);
        let isolated = if previous.is_none() {
            let path = std::env::temp_dir().join(format!(
                "helm-desktop-session-{}-{}.toml",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            ));
            std::env::set_var(SESSION_FILE_ENV, &path);
            true
        } else {
            false
        };
        let state = ShellState::open(dir).expect("workspace must open");
        if isolated {
            match previous {
                Some(value) => std::env::set_var(SESSION_FILE_ENV, value),
                None => std::env::remove_var(SESSION_FILE_ENV),
            }
        }
        drop(owned_guard);
        state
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

    /// phase-2b-ii-session-restore task 4.1: `HELM_SESSION_FILE` attaches that
    /// store at open (same injection shape as settings).
    #[test]
    fn session_env_override_attaches_the_store_at_open() {
        use crate::session_file::{ENV_LOCK, SESSION_FILE_ENV};

        let _guard = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("a.txt"), b"a").expect("write");
        let session_dir = tempfile::tempdir().expect("session dir");
        let session_file = session_dir.path().join("session.toml");
        let previous = std::env::var_os(SESSION_FILE_ENV);
        std::env::set_var(SESSION_FILE_ENV, &session_file);

        let state = ShellState::open(dir.path()).expect("workspace must open");
        assert!(
            state.session_error().is_none(),
            "resolve via env override must not surface a session_error"
        );
        let attached = state.with_workspace(|ws, _, _| {
            ws.session_store().map(|s| s.path().to_path_buf())
        });
        assert_eq!(
            attached.as_deref(),
            Some(session_file.as_path()),
            "shell must attach the HELM_SESSION_FILE store"
        );

        match previous {
            Some(value) => std::env::set_var(SESSION_FILE_ENV, value),
            None => std::env::remove_var(SESSION_FILE_ENV),
        }
    }

    /// Missing session.toml keeps both panes on the launch root (not VFS `/`).
    #[test]
    fn missing_session_file_opens_both_panes_on_launch_root() {
        use crate::session_file::{ENV_LOCK, SESSION_FILE_ENV};
        use helm_vfs::VPath;

        let _guard = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("a.txt"), b"a").expect("write");
        let session_dir = tempfile::tempdir().expect("session dir");
        let session_file = session_dir.path().join("session.toml");
        assert!(!session_file.exists(), "fixture must start without a store file");
        let previous = std::env::var_os(SESSION_FILE_ENV);
        std::env::set_var(SESSION_FILE_ENV, &session_file);

        let state = ShellState::open(dir.path()).expect("workspace must open");
        let root = VPath::from_os_path(
            &std::fs::canonicalize(dir.path()).expect("canonicalize launch root"),
        )
        .expect("launch root vpath");
        let root_display = root.display();

        let (left, right) = state.with_workspace(|ws, _, _| {
            (
                ws.column(helm_core::PaneSide::Left)
                    .active()
                    .path()
                    .display(),
                ws.column(helm_core::PaneSide::Right)
                    .active()
                    .path()
                    .display(),
            )
        });
        assert_eq!(left, root_display, "left pane must open on launch root");
        assert_eq!(right, root_display, "right pane must open on launch root");

        match previous {
            Some(value) => std::env::set_var(SESSION_FILE_ENV, value),
            None => std::env::remove_var(SESSION_FILE_ENV),
        }
    }

    /// Existing session.toml restores distinct left/right paths through ShellState::open.
    #[test]
    fn existing_session_file_restores_pane_paths_at_open() {
        use crate::session_file::{ENV_LOCK, SESSION_FILE_ENV};
        use helm_core::{PaneSession, Session, SessionStore, TabSession};
        use helm_vfs::VPath;

        let _guard = ENV_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let fixture = tempfile::tempdir().expect("fixture");
        let left_dir = fixture.path().join("left-pane");
        let right_dir = fixture.path().join("right-pane");
        std::fs::create_dir(&left_dir).expect("left dir");
        std::fs::create_dir(&right_dir).expect("right dir");
        std::fs::write(left_dir.join("l.txt"), b"l").expect("seed left");
        std::fs::write(right_dir.join("r.txt"), b"r").expect("seed right");

        let left_vp = VPath::from_os_path(&std::fs::canonicalize(&left_dir).expect("canon left"))
            .expect("left vpath")
            .display();
        let right_vp =
            VPath::from_os_path(&std::fs::canonicalize(&right_dir).expect("canon right"))
                .expect("right vpath")
                .display();

        let session_dir = tempfile::tempdir().expect("session dir");
        let session_file = session_dir.path().join("session.toml");
        let store = SessionStore::at(&session_file);
        store
            .save(&Session {
                active_side: helm_core::PaneSide::Right,
                left: PaneSession {
                    active_tab: 0,
                    tabs: vec![TabSession {
                        path: left_vp.clone(),
                        ..TabSession::default()
                    }],
                },
                right: PaneSession {
                    active_tab: 0,
                    tabs: vec![TabSession {
                        path: right_vp.clone(),
                        ..TabSession::default()
                    }],
                },
            })
            .expect("seed session.toml");

        let previous = std::env::var_os(SESSION_FILE_ENV);
        std::env::set_var(SESSION_FILE_ENV, &session_file);

        // Launch root is the fixture parent — restore must ignore it for reachable tabs.
        let state = ShellState::open(fixture.path()).expect("workspace must open");
        let (left, right, active) = state.with_workspace(|ws, _, _| {
            (
                ws.column(helm_core::PaneSide::Left)
                    .active()
                    .path()
                    .display(),
                ws.column(helm_core::PaneSide::Right)
                    .active()
                    .path()
                    .display(),
                ws.active_side(),
            )
        });
        assert_eq!(left, left_vp, "left pane must restore from session.toml");
        assert_eq!(right, right_vp, "right pane must restore from session.toml");
        assert_eq!(
            active,
            helm_core::PaneSide::Right,
            "active_side must restore from session.toml"
        );

        match previous {
            Some(value) => std::env::set_var(SESSION_FILE_ENV, value),
            None => std::env::remove_var(SESSION_FILE_ENV),
        }
    }
}
