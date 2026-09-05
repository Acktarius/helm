//! Windows/macOS native source gestures and validated Wry destination events.
use super::{next_id, Event, Result, Source};
use std::sync::{Arc, Mutex, OnceLock};
use tauri::WebviewWindow;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod macos;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod windows;

#[derive(Default)]
struct Native {
    source: Option<Arc<Source>>,
    incoming: Option<u64>,
}
static NATIVE: OnceLock<Mutex<Native>> = OnceLock::new();
fn state() -> &'static Mutex<Native> {
    NATIVE.get_or_init(Mutex::default)
}
pub(super) fn install(window: WebviewWindow) -> Result<()> {
    let events = window.clone();
    let receive = Arc::new(
        move |kind: &str,
              x: f64,
              y: f64,
              incoming: Option<Result<Vec<String>>>,
              shift: bool,
              ctrl: bool| {
            let Ok(mut state) = state().lock() else {
                return;
            };
            let source_id = state.source.as_ref().map(|s| s.id);
            let id = *state
                .incoming
                .get_or_insert_with(|| source_id.unwrap_or_else(next_id));
            let mut out = Event::new(
                id,
                match kind {
                    "drop" => "drop",
                    "leave" => "leave",
                    _ => "over",
                },
            );
            #[cfg(target_os = "windows")]
            let scale = events.scale_factor().unwrap_or(1.0);
            #[cfg(target_os = "macos")]
            let scale = 1.0;
            out.x = x / scale;
            out.y = y / scale;
            if let Some(source) = &state.source {
                out.within_helm = true;
                out.source_pane = Some(source.pane);
            }
            (out.shift, out.ctrl) = (shift, ctrl);
            if let Some(incoming) = incoming {
                match incoming {
                    Ok(paths) => {
                        if kind == "drop" {
                            out.paths = Some(paths);
                        }
                    }
                    Err(error) => {
                        out.kind = "error";
                        out.error = Some(error);
                    }
                }
            }
            if kind == "drop" || kind == "leave" {
                state.incoming = None;
            }
            drop(state);
            out.emit(&events);
        },
    );
    #[cfg(target_os = "windows")]
    {
        windows::install(window, receive)
    }
    #[cfg(target_os = "macos")]
    {
        macos::install(window, receive)
    }
}
pub(super) fn start(window: WebviewWindow, source: Arc<Source>, _x: f64, _y: f64) -> Result<()> {
    {
        let mut state = state()
            .lock()
            .map_err(|_| "Native drag state is unavailable")?;
        if state.source.is_some() {
            return Err("A native drag is already active".into());
        }
        state.source = Some(source.clone());
    }
    let events = window.clone();
    window
        .run_on_main_thread(move || {
            #[cfg(target_os = "windows")]
            {
                let result = windows::start(&source.paths);
                end(events, source.id, result.err());
            }
            #[cfg(target_os = "macos")]
            {
                let id = source.id;
                let finished = events.clone();
                if let Err(error) = macos::start(&events, &source.paths, move || {
                    end(finished.clone(), id, None)
                }) {
                    end(events, id, Some(error));
                }
            }
        })
        .map_err(|e| e.to_string())
}
fn end(window: WebviewWindow, id: u64, error: Option<String>) {
    let events = window.clone();
    // Queue cleanup after Wry's drop events from the native modal loop.
    let _ = window.run_on_main_thread(move || {
        if let Ok(mut state) = state().lock() {
            if state.source.as_ref().is_some_and(|s| s.id == id) {
                state.source = None;
            }
        }
        let mut event = Event::new(id, if error.is_some() { "error" } else { "end" });
        event.error = error;
        event.emit(&events);
    });
}
pub(super) fn finish(_window: WebviewWindow, _id: u64, _accepted: bool) -> Result<()> {
    Ok(())
}
