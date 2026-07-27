//! Helm's desktop shell: a Tauri window over the headless core.
//!
//! # What this is
//!
//! A shell, in the strict sense. It owns one [`Workspace`](helm_core::Workspace),
//! opens a window, and forwards everything the window asks for to `helm-api`.
//! Cursor, selection, sort, filter, tabs, history and key bindings all live in
//! `helm-core`; this crate renders them and nothing more.
//!
//! # What this is not, yet
//!
//! **A file manager.** Every write operation is absent: copy, move, delete and
//! rename resolve as bindings but reach no engine, because the operation engine
//! is Phase 3A-ii. This slice is a *navigator*, and it is written to make that
//! obvious rather than to imply otherwise — a user who believes F5 copied
//! something has lost data they think they have.
//!
//! # Layout
//!
//! | Module | Role |
//! | ------ | ---- |
//! | [`state`] | the one `Workspace`, and the lock around it |
//! | [`bridge`] | the only place the renderer meets `helm-api` — forwards, never decides |
//! | [`events`] | forwarding core's invalidation events to the webview |
//! | [`webkit`] | the Linux blank-window workaround R9 found |
//! | [`error`] | what a failure looks like on the wire |

mod acceptance;
mod bridge;
mod error;
mod events;
mod state;
mod webkit;

pub use error::ShellError;
pub use state::ShellState;

use std::path::PathBuf;

/// Run the shell against `root`, or the current directory if none is given.
///
/// # Errors
///
/// Fails if the workspace cannot be opened — a missing or unreadable root.
/// There is nothing to render without one, so this is fatal rather than an
/// empty window.
pub fn run(root: Option<PathBuf>) -> Result<(), ShellError> {
    // Before the builder, never after: WebKitGTK reads this when it
    // initialises its compositor, so setting it later has no effect and the
    // window silently never maps.
    let outcome = webkit::apply_webkit_workarounds();
    if outcome == webkit::WorkaroundOutcome::Applied {
        eprintln!(
            "helm-desktop: set {}=1 (WebKitGTK renders nothing without it on some systems)",
            webkit::DMABUF_VAR
        );
    }

    let root = match root {
        Some(root) => root,
        None => std::env::current_dir()
            .map_err(|err| ShellError::Startup(format!("no working directory: {err}")))?,
    };
    let state = ShellState::open(&root)?;
    let autorun = acceptance::is_autorun();

    tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            events::spawn_pump(app.handle().clone());
            if autorun {
                // The watchdog is what turns "rendered nothing" into a
                // failure rather than a hang; the touch is what gives the
                // event path something to carry.
                acceptance::spawn_watchdog();
                acceptance::touch_for_events(root.clone());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bridge::dispatch_command,
            bridge::run_query,
            acceptance::autorun_requested,
            acceptance::report_acceptance
        ])
        .run(tauri::generate_context!())
        .map_err(|err| ShellError::Startup(err.to_string()))
}
