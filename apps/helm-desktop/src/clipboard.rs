//! Native clipboard IPC. Slow owner reads stay outside workspace/gateway locks.
use crate::{bridge, ShellState};
use helm_api::{Command, JobId, JobState, Query, QueryResult};
use helm_platform::clipboard::{CutTracker, Files, ReadDecision, Result, Write};
use serde::Serialize;
use std::{
    future::Future,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};
use tauri::{AppHandle, State};

#[cfg(target_os = "linux")]
#[path = "clipboard/linux.rs"]
mod native;
#[cfg(any(target_os = "windows", target_os = "macos"))]
use helm_platform::clipboard::native;

#[derive(Default)]
pub struct ClipboardState {
    tracker: Mutex<CutTracker>,
    reconciling: AtomicBool,
}
struct ReconcilePermit<'a>(&'a AtomicBool);
impl Drop for ReconcilePermit<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}
impl ClipboardState {
    async fn reconcile(
        &self,
        can_clear: bool,
        work: impl Future<Output = Result<()>>,
    ) -> Result<()> {
        if !can_clear
            || self
                .reconciling
                .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
                .is_err()
        {
            return Ok(());
        }
        let _permit = ReconcilePermit(&self.reconciling);
        work.await
    }
    fn with<T>(&self, f: impl FnOnce(&mut CutTracker) -> Result<T>) -> Result<T> {
        f(&mut *self
            .tracker
            .lock()
            .map_err(|_| "Clipboard state is unavailable")?)
    }
}
#[derive(Serialize)]
pub enum ReadResult {
    Offer { lease: u64, files: Files },
    Consumed { job: JobId },
}

// GTK uses asynchronous main-loop callbacks. Win32 delayed rendering and
// AppKit's synchronous reads run on a worker, constructing native objects there.
fn schedule_native(app: &AppHandle, work: impl FnOnce() + Send + 'static) -> Result<()> {
    #[cfg(target_os = "linux")]
    {
        app.run_on_main_thread(work)
            .map_err(|error| error.to_string())
    }
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let _ = app;
        tauri::async_runtime::spawn_blocking(move || native::run(work));
        Ok(())
    }
}

async fn on_native<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    schedule_native(app, move || {
        let _ = tx.try_send(work());
    })?;
    rx.recv().await.ok_or("Clipboard request was interrupted")?
}

/// Tell core the Cut offer its pending-cut rows describe is not (or is no
/// longer) on the OS clipboard.
///
/// This shell is the only component that can know either fact: core never
/// touches a native clipboard, and `file-interchange` says outstanding
/// sources stay identifiable only "until the offer is replaced or cleared".
///
/// Best-effort by design — a workspace that has already shut down, or a
/// registry refusal, must not turn a clipboard failure into a second one for
/// the user. The pending state simply stays until the next staging replaces
/// it, which is the same fail-safe direction the rest of this change takes.
fn report_offer_lost(shell: &ShellState) {
    let _ = bridge::dispatch(
        shell,
        Command::Execute {
            id: "file.clipboard_offer_lost".into(),
            args: serde_json::Value::Null,
        },
    );
}

#[tauri::command]
pub async fn clipboard_write(
    app: AppHandle,
    state: State<'_, ClipboardState>,
    shell: State<'_, ShellState>,
    payload: Write,
) -> Result<()> {
    let lease = state.with(CutTracker::begin)?;
    let result = on_native(&app, move || native::write(payload)).await;
    state.with(|s| s.finish(lease, None))?;
    if result.is_err() {
        // The offer never reached the clipboard at all, so nothing is waiting
        // to be moved and nothing can be pasted.
        report_offer_lost(&shell);
    }
    result
}
#[tauri::command]
pub async fn clipboard_read(
    app: AppHandle,
    state: State<'_, ClipboardState>,
) -> Result<ReadResult> {
    let lease = state.with(CutTracker::begin)?;
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    if let Err(error) = schedule_native(&app, move || {
        native::read(Box::new(move |result| {
            let _ = tx.try_send(result);
        }))
    }) {
        state.with(|s| s.finish(lease, None))?;
        return Err(error.to_string());
    }
    let result = rx
        .recv()
        .await
        .ok_or_else(|| "Clipboard request was interrupted".to_string())
        .and_then(|r| r);
    match result {
        Err(error) => {
            state.with(|s| s.finish(lease, None))?;
            Err(error)
        }
        Ok(offer) => {
            match state.with(|s| s.observe(lease, offer.epoch, offer.files.cut, offer.owned))? {
                ReadDecision::Available => Ok(ReadResult::Offer {
                    lease,
                    files: offer.files,
                }),
                ReadDecision::Consumed(job) => Ok(ReadResult::Consumed {
                    job: JobId::new(job),
                }),
            }
        }
    }
}
#[tauri::command]
pub async fn clipboard_finish(
    state: State<'_, ClipboardState>,
    lease: u64,
    job: Option<JobId>,
) -> Result<()> {
    state.with(|s| s.finish(lease, job.map(|id| id.get())))
}
fn clean_move(state: JobState, failures: u64, skipped: u64) -> bool {
    state == JobState::Completed && failures == 0 && skipped == 0
}
#[tauri::command]
pub async fn clipboard_reconcile(
    app: AppHandle,
    state: State<'_, ClipboardState>,
    shell: State<'_, ShellState>,
) -> Result<()> {
    state
        .reconcile(native::CAN_CLEAR, async {
            let (epoch, token) = on_native(&app, || Ok(native::identity())).await?;
            if state.with(|s| Ok(s.offer_lost(epoch, token.as_deref())))? {
                // Another application owns the clipboard now. Whatever Helm
                // still shows as pending describes an offer that has been
                // replaced — and the replacement is deliberately left alone
                // (design decision 6's "never clear a newer clipboard owner").
                report_offer_lost(&shell);
            }
            let job = state.with(|s| Ok(s.clear_candidate(epoch, token.as_deref())))?;
            if let Some(job) = job {
                let result = bridge::ask(
                    &shell,
                    Query::Job {
                        job: JobId::new(job),
                    },
                )
                .map_err(|e| e.reason)?;
                if let QueryResult::Job(Some(info)) = result {
                    if clean_move(info.state, info.failure_count, info.skipped) {
                        if let Some(token) = token {
                            on_native(&app, move || native::clear(epoch, &token)).await?;
                        }
                    }
                }
            }
            Ok(())
        })
        .await
}

#[cfg(test)]
mod tests {
    #[test]
    fn held_native_reconciliation_admits_only_one_worker() {
        tauri::async_runtime::block_on(async {
            let state = std::sync::Arc::new(super::ClipboardState::default());
            let work = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let (release, mut held) = tauri::async_runtime::channel(1);
            let (started, mut observed) = tauri::async_runtime::channel(1);
            let first_state = state.clone();
            let first_work = work.clone();
            let first = tauri::async_runtime::spawn(async move {
                first_state
                    .reconcile(true, async {
                        first_work.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        started.send(()).await.unwrap();
                        held.recv().await.unwrap();
                        Ok(())
                    })
                    .await
            });
            observed.recv().await.unwrap();
            for _ in 0..20 {
                state
                    .reconcile(true, async {
                        work.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        Ok(())
                    })
                    .await
                    .unwrap();
            }
            assert_eq!(work.load(std::sync::atomic::Ordering::SeqCst), 1);
            release.send(()).await.unwrap();
            first.await.unwrap().unwrap();
            assert!(state
                .reconcile(true, async { Err("probe failed".into()) })
                .await
                .is_err());
            state
                .reconcile(true, async {
                    work.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    Ok(())
                })
                .await
                .unwrap();
            assert_eq!(work.load(std::sync::atomic::Ordering::SeqCst), 2);
            state
                .reconcile(false, async {
                    work.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    Ok(())
                })
                .await
                .unwrap();
            assert_eq!(
                work.load(std::sync::atomic::Ordering::SeqCst),
                2,
                "retention-only platforms never call native reconciliation"
            );
        });
    }
    #[test]
    fn skipped_move_does_not_consume_clipboard() {
        assert!(super::clean_move(helm_api::JobState::Completed, 0, 0));
        assert!(!super::clean_move(
            helm_api::JobState::CompletedWithErrors,
            0,
            1
        ));
        assert!(!super::clean_move(helm_api::JobState::Cancelled, 0, 0));
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "Explicit native GTK test: requires DISPLAY and runs alone"]
    fn native_clipboard_round_trip_preserves_paths_and_new_owner() {
        use helm_platform::clipboard::Files;
        let _env = helm_testkit::env::env_lock();
        let root = tempfile::tempdir().unwrap();
        let _stores = crate::test_support::pin_stores_in(root.path());
        let source = root.path().join("source");
        let destination = root.path().join("destination");
        std::fs::create_dir(&source).unwrap();
        std::fs::create_dir(&destination).unwrap();
        let names = ["clipboard a&雪#%.txt", "new\nline"];
        let paths: Vec<String> = names
            .iter()
            .map(|name| {
                let path = source.join(name);
                std::fs::write(&path, name.as_bytes()).unwrap();
                path.to_str().unwrap().to_owned()
            })
            .collect();
        let shell = crate::ShellState::open(&destination).unwrap();
        gtk::init().expect("GTK display");
        super::native::write(super::Write::Files(
            Files::new(paths.clone(), true).unwrap(),
        ))
        .unwrap();
        while glib::MainContext::default().pending() {
            glib::MainContext::default().iteration(false);
        }
        let (epoch, token) = super::native::identity();
        let result = std::rc::Rc::new(std::cell::RefCell::new(None));
        let observed = result.clone();
        super::native::read(Box::new(move |files| *observed.borrow_mut() = Some(files)));
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while result.borrow().is_none() {
            assert!(std::time::Instant::now() < until, "native callback");
            glib::MainContext::default().iteration(false);
        }
        let offer = result.borrow_mut().take().unwrap().unwrap();
        assert_eq!(offer.files.paths, paths);
        assert!(offer.files.cut);
        let helm_api::QueryResult::Workspace(workspace) =
            crate::bridge::ask(&shell, helm_api::Query::Workspace).unwrap()
        else {
            panic!("workspace")
        };
        let command = helm_api::Command::ImportFiles {
            destination: helm_api::FileDestination {
                pane: helm_api::PaneSide::Left,
                tab: workspace.left.active_tab,
                path: helm_vfs::VPath::from_os_path(&destination)
                    .unwrap()
                    .to_string()
                    .into(),
            },
            sources: offer.files.paths,
            intent: helm_api::FileTransferIntent::Move,
            conflict: helm_api::ConflictPolicy::Ask,
            error: helm_api::ErrorPolicy::Continue,
        };
        let Some(helm_api::QueryResult::JobQueued(job)) =
            crate::bridge::dispatch(&shell, command).unwrap()
        else {
            panic!("queued job")
        };
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let helm_api::QueryResult::Job(Some(info)) =
                crate::bridge::ask(&shell, helm_api::Query::Job { job }).unwrap()
            else {
                panic!("job")
            };
            if info.state.is_terminal() {
                assert!(super::clean_move(
                    info.state,
                    info.failure_count,
                    info.skipped
                ));
                break;
            }
            assert!(std::time::Instant::now() < until);
            std::thread::yield_now();
        }
        for name in names {
            assert_eq!(
                std::fs::read(destination.join(name)).unwrap(),
                name.as_bytes()
            );
            assert!(!source.join(name).exists());
        }
        super::native::write(super::Write::Text("replacement text".into())).unwrap();
        assert!(!super::native::clear(epoch, token.as_deref().unwrap()).unwrap());
    }
}
