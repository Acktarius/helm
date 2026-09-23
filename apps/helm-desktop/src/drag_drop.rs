// Native gestures own immutable file references; core owns every mutation.
use crate::{bridge, ShellState};
use helm_api::{FileSource, PaneSide, Query, QueryResult};
use helm_platform::clipboard::{Files, Result};
use serde::Serialize;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex,
};
use tauri::{Emitter, Manager, State, WebviewWindow};

#[cfg(target_os = "linux")]
#[path = "drag_drop/linux.rs"]
mod native;
#[cfg(not(target_os = "linux"))]
#[path = "drag_drop/portable.rs"]
mod native;

static NEXT: AtomicU64 = AtomicU64::new(1);
fn next_id() -> u64 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}
struct Source {
    id: u64,
    paths: Vec<String>,
    pane: PaneSide,
}
#[derive(Default)]
struct DragStore {
    prepared: Option<Arc<Source>>,
}
impl DragStore {
    fn prepare(&mut self, paths: Vec<String>, pane: PaneSide) -> Result<u64> {
        if self.prepared.is_some() {
            return Err(
                "A drag capture is already pending; release the pointer and try again".into(),
            );
        }
        let files = Files::new(paths, false)?;
        let id = next_id();
        self.prepared = Some(Arc::new(Source {
            id,
            paths: files.paths,
            pane,
        }));
        Ok(id)
    }
    fn take(&mut self, id: u64) -> Result<Arc<Source>> {
        if self.prepared.as_ref().map(|s| s.id) != Some(id) {
            return Err("The drag capture expired; drag again".into());
        }
        self.prepared
            .take()
            .ok_or_else(|| "The drag capture expired".into())
    }
    fn cancel(&mut self, id: u64) {
        if self.prepared.as_ref().map(|s| s.id) == Some(id) {
            self.prepared = None;
        }
    }
}
#[derive(Default)]
pub struct DragState(Mutex<DragStore>);
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: u64,
    kind: &'static str,
    x: f64,
    y: f64,
    within_helm: bool,
    source_pane: Option<PaneSide>,
    shift: bool,
    ctrl: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    paths: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}
impl Event {
    fn new(id: u64, kind: &'static str) -> Self {
        Self {
            id,
            kind,
            x: 0.0,
            y: 0.0,
            within_helm: false,
            source_pane: None,
            shift: false,
            ctrl: false,
            paths: None,
            error: None,
        }
    }
    fn fits(&self) -> bool {
        struct Budget(usize);
        impl std::io::Write for Budget {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0 = self.0.saturating_add(bytes.len());
                if self.0 > helm_platform::clipboard::MAX_BYTES {
                    return Err(std::io::Error::other("Native drag event is too large"));
                }
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        serde_json::to_writer(Budget(0), self).is_ok()
    }
    fn emit(self, window: &WebviewWindow) {
        if self.fits() {
            let _ = window.emit("helm-native-drag", self);
        } else {
            let _ = native::finish(window.clone(), self.id, false);
            let mut error = Self::new(self.id, "error");
            error.error = Some("The encoded drop is too large; choose a smaller batch".into());
            let _ = window.emit("helm-native-drag", error);
        }
    }
}
pub fn setup(app: &tauri::App) -> Result<()> {
    if let Some(window) = app.get_webview_window("main") {
        native::install(window)?;
    }
    Ok(())
}
#[tauri::command]
pub async fn drag_prepare(
    source: FileSource,
    shell: State<'_, ShellState>,
    state: State<'_, DragState>,
) -> Result<u64> {
    let export = bridge::ask(
        &shell,
        Query::ExportFiles {
            source_id: source.source_id,
            pane: source.pane,
            tab: source.tab,
            generation: source.generation,
            fallback_index: source.fallback_index,
            require_native: true,
        },
    )
    .map_err(|e| e.reason)?;
    let QueryResult::FileExport(export) = export else {
        return Err("The drag source is unavailable".into());
    };
    let paths = export
        .entries
        .into_iter()
        .map(|entry| {
            entry.os_path.ok_or_else(|| {
                "Copy these files locally before dragging to another application".to_owned()
            })
        })
        .collect::<Result<Vec<_>>>()?;
    state
        .0
        .lock()
        .map_err(|_| "Drag state is unavailable")?
        .prepare(paths, source.pane)
}
#[tauri::command]
pub async fn drag_start(
    window: WebviewWindow,
    state: State<'_, DragState>,
    id: u64,
    x: f64,
    y: f64,
) -> Result<()> {
    let source = state
        .0
        .lock()
        .map_err(|_| "Drag state is unavailable")?
        .take(id)?;
    native::start(window, source, x, y)
}
#[tauri::command]
pub async fn drag_cancel(state: State<'_, DragState>, id: u64) -> Result<()> {
    state
        .0
        .lock()
        .map_err(|_| "Drag state is unavailable")?
        .cancel(id);
    Ok(())
}
#[tauri::command]
pub async fn drag_finish(window: WebviewWindow, id: u64, accepted: bool) -> Result<()> {
    native::finish(window, id, accepted)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// An absolute OS path on this platform (`/x` is not one on Windows).
    fn os(path: &str) -> String {
        if cfg!(windows) {
            format!("C:{path}")
        } else {
            path.to_owned()
        }
    }
    #[test]
    fn captured_drag_is_exact_and_stale_cancel_cannot_remove_next_source() {
        let mut state = DragStore::default();
        let paths = vec![os("/a &雪#%\n.txt")];
        let first = state
            .prepare(paths.clone(), helm_api::PaneSide::Left)
            .unwrap();
        assert!(state
            .prepare(vec![os("/other")], helm_api::PaneSide::Right)
            .is_err());
        let captured = state.take(first).unwrap();
        assert_eq!(captured.paths, paths);
        let second = state
            .prepare(vec![os("/second")], helm_api::PaneSide::Right)
            .unwrap();
        state.cancel(first);
        assert_eq!(state.take(second).unwrap().paths, [os("/second")]);
        assert_eq!(captured.paths, paths);
    }
    #[test]
    fn incoming_event_refuses_escaped_json_beyond_the_handoff_budget() {
        let mut event = Event::new(4, "drop");
        event.paths = Some(vec![format!("/{}", "\u{1}".repeat(2 * 1024 * 1024))]);
        assert!(!event.fits());
        event.paths = Some(vec!["/a &雪#%\n.txt".into()]);
        assert!(event.fits());
    }
}
