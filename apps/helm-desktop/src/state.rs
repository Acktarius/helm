//! The shell's single piece of state: one [`Workspace`], plus the registry
//! and keymap every dispatch needs.
//!
//! One workspace, held here, reached only through `helm-api`. The rendering
//! layer keeps scroll offset and viewport geometry and nothing else — cursor,
//! selection, sort, filter, tabs and history all live below this line.
//!
//! That is not tidiness. Two sources of truth for a selection is a display
//! bug today and a delete aimed at the wrong file the moment Phase 3A-ii
//! lands, because the selection is what an operation acts on.

use std::path::Path;
use std::sync::Mutex;

use helm_core::{build_registry, default_keymap, Keymap, Registry, Workspace};
use helm_vfs::{MountTable, VPath};

use crate::error::ShellError;

/// Everything the shell owns, behind one lock.
///
/// A `Mutex` rather than finer-grained locking because Tauri hands commands
/// to a thread pool and `handle_command` takes `&mut Workspace`: the lock is
/// the thing that makes concurrent IPC calls safe, and the critical sections
/// are a query or a command against in-memory state, never I/O — enumeration
/// already runs on `helm-core`'s own workers.
pub struct ShellState {
    inner: Mutex<Inner>,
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
    pub fn open(root: &Path) -> Result<Self, ShellError> {
        let canonical = std::fs::canonicalize(root)
            .map_err(|err| ShellError::Startup(format!("{}: {err}", root.display())))?;
        let vpath = VPath::from_os_path(&canonical)
            .map_err(|err| ShellError::Startup(format!("{}: {err}", canonical.display())))?;
        let workspace = Workspace::new(MountTable::platform_local(), vpath.clone(), vpath)
            .map_err(|err| ShellError::Startup(err.to_string()))?;
        Ok(Self {
            inner: Mutex::new(Inner {
                workspace,
                registry: build_registry().map_err(|err| ShellError::Startup(err.to_string()))?,
                keymap: default_keymap().map_err(|err| ShellError::Startup(err.to_string()))?,
            }),
        })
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

    /// Run `f` against the workspace immutably — the query path.
    pub fn with_workspace<T>(
        &self,
        f: impl FnOnce(&Workspace, &Registry<Workspace>, &Keymap) -> T,
    ) -> T {
        let inner = lock(&self.inner);
        f(&inner.workspace, &inner.registry, &inner.keymap)
    }

    /// Take every event core has queued since the last call.
    ///
    /// # Why this drains instead of blocking
    ///
    /// See FINDING-2. `Workspace::events()` hands back
    /// `&std::sync::mpsc::Receiver`, which is neither cloneable nor `Sync`
    /// and borrows the workspace — so a thread cannot hold it and wait.
    /// Blocking on `recv()` would mean holding the workspace borrow for the
    /// whole wait, during which no command or query could run: the window
    /// would be frozen between events.
    ///
    /// So the caller polls this on a short interval and this drains what has
    /// arrived. It is polling, which is the shape the architecture avoids
    /// everywhere else, and it is confined here so that fixing the API
    /// upstream deletes this method rather than rippling.
    ///
    /// `try_recv` in a loop, never `recv`: the lock is held for the drain and
    /// nothing else, so a burst of events costs one acquisition rather than
    /// one per event.
    pub fn drain_events(&self) -> Vec<helm_api::Event> {
        let inner = lock(&self.inner);
        let mut out = Vec::new();
        while let Ok(tagged) = inner.workspace.events().try_recv() {
            // `to_api_event` returns `None` for anything with no wire
            // representation; such an event is not "dropped" in a way a
            // consumer could miss, because every wire event is
            // invalidation-shaped and recoverable by re-querying.
            if let Some(event) = helm_core::to_api_event(tagged) {
                out.push(event);
            }
        }
        out
    }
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
}
