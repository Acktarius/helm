//! Helm's desktop shell: a Tauri window over the headless core.
//!
//! # What this is
//!
//! A shell, in the strict sense. It owns one [`Workspace`](helm_core::Workspace),
//! opens a window, and forwards everything the window asks for to `helm-api`.
//! Cursor, selection, sort, filter, tabs, history and key bindings all live in
//! `helm-core`; this crate renders them and nothing more.
//!
//! At open it attaches one operation engine to a durable queue directory so
//! file and job commands reach core the same way navigation does. Progress
//! strip and conflict UI land in later task groups; the bridge itself no
//! longer invents a write refusal.
//!
//! # Layout
//!
//! | Module | Role |
//! | ------ | ---- |
//! | [`state`] | the one `Workspace`, queue attach, and the lock around it |
//! | [`queue_dir`] | durable queue path policy (`HELM_QUEUE_DIR` / platform default) |
//! | [`settings_file`] | settings file path policy (`HELM_SETTINGS_FILE` / platform default) |
//! | [`keymap_file`] | keymap override file path policy (`HELM_KEYMAP_FILE` / platform default) |
//! | [`session_file`] | session file path policy (`HELM_SESSION_FILE` / platform default) |
//! | [`bridge`] | the only place the renderer meets `helm-api` — forwards, never decides |
//! | [`events`] | forwarding core's invalidation events to the webview |
//! | [`webkit`] | the Linux blank-window workaround R9 found |
//! | [`e2e_bridge`] | feature-gated Playwright ↔ WebKitGTK control server |
//! | [`error`] | what a failure looks like on the wire |

mod acceptance;
mod bridge;
mod e2e_bridge;
mod error;
mod events;
pub mod keymap_file;
pub mod queue_dir;
mod queue_loop;
pub mod session_file;
pub mod settings_file;
mod state;
mod webkit;

pub use e2e_bridge::{bridge_compiled_in, SOCKET_PATH};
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
    let mode = acceptance::autorun_mode();

    let builder = tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            events::spawn_pump(app.handle().clone());
            match mode {
                acceptance::AutorunMode::Acceptance => {
                    // The watchdog is what turns "rendered nothing" into a
                    // failure rather than a hang; the touch is what gives the
                    // event path something to carry.
                    acceptance::spawn_watchdog();
                    acceptance::touch_for_events(root.clone());
                }
                acceptance::AutorunMode::Queue => {
                    acceptance::spawn_watchdog();
                    queue_loop::spawn(app.handle().clone(), queue_loop::QueueScenario::Full);
                }
                acceptance::AutorunMode::QueueRestart => {
                    acceptance::spawn_watchdog();
                    queue_loop::spawn(app.handle().clone(), queue_loop::QueueScenario::Restart);
                }
                acceptance::AutorunMode::Intro => {
                    // The watchdog is the only Rust-side involvement: unlike
                    // Queue/QueueRestart (driven entirely against
                    // `ShellState`), the intro's dismissal is frontend state
                    // (a Solid signal, a `<dialog>`) that only the frontend
                    // can observe — see `intro_autorun_requested` /
                    // `report_intro_result` in `acceptance.rs`.
                    acceptance::spawn_watchdog();
                }
                acceptance::AutorunMode::ThemeCycle => {
                    // Same shape as Intro: the DOM attribute and the
                    // `execute("ui.theme_cycle")` call both live in the
                    // frontend, so the watchdog is the only thing Rust needs
                    // to do here — see `theme_cycle_autorun_requested` /
                    // `report_theme_cycle_result` in `acceptance.rs`.
                    acceptance::spawn_watchdog();
                }
                acceptance::AutorunMode::Overlays => {
                    // Same shape as Intro / ThemeCycle: palette open state
                    // and the Hotlist re-query live in the frontend — see
                    // `overlays_autorun_requested` / `report_overlays_result`.
                    acceptance::spawn_watchdog();
                }
                acceptance::AutorunMode::LocationsMenu => {
                    // Same shape as Overlays: overlay open + Workspace
                    // re-query live in the frontend — see
                    // `locations_menu_autorun_requested` /
                    // `report_locations_menu_result`.
                    acceptance::spawn_watchdog();
                }
                acceptance::AutorunMode::ConfigUi => {
                    // Same shape as Overlays / LocationsMenu: the Config UI
                    // overlay's open state, the theme pick and the rebind all
                    // live in the frontend, which re-reads core after each —
                    // see `config_ui_autorun_requested` /
                    // `report_config_ui_result`.
                    acceptance::spawn_watchdog();
                }
                acceptance::AutorunMode::Off => {}
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bridge::dispatch_command,
            bridge::run_query,
            bridge::queue_status,
            bridge::config_diagnostics,
            acceptance::autorun_requested,
            acceptance::report_acceptance,
            acceptance::intro_autorun_requested,
            acceptance::report_intro_result,
            acceptance::theme_cycle_autorun_requested,
            acceptance::report_theme_cycle_result,
            acceptance::overlays_autorun_requested,
            acceptance::report_overlays_result,
            acceptance::locations_menu_autorun_requested,
            acceptance::report_locations_menu_result,
            acceptance::config_ui_autorun_requested,
            acceptance::report_config_ui_result
        ]);

    // Playwright control server — only compiled in for e2e/CI builds.
    #[cfg(feature = "e2e-testing")]
    let builder = e2e_bridge::attach_plugin(builder);

    builder
        .run(tauri::generate_context!())
        .map_err(|err| ShellError::Startup(err.to_string()))
}
