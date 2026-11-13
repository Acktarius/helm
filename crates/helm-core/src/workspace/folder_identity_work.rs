//! Workspace-owned resolution lifecycle. Native work never borrows Workspace.
//!
//! Task 4.1 owns the missing-favorite trigger and consumption of these internal
//! outcomes. No command, offer, capture or sidecar publication is exposed here.
use super::Workspace;
use crate::Clock;
use helm_platform::folder_identity::{
    FolderIdentity, FolderIdentityPort, IdentityBudget, IdentityCancelToken, IdentityError,
    IdentityPlatform, IdentityResolution, OsFolderIdentity,
};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const MAX_RETAINED: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct IdentityJobId(u64);

#[derive(Debug, Clone)]
pub(super) struct IdentityRequest {
    pub intent: String,
    pub recorded_path: PathBuf,
    pub identity: FolderIdentity,
    pub timeout: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum IdentityAdmissionError {
    Busy,
    InvalidRequest,
    JobIdsExhausted,
    WorkerStart(std::io::ErrorKind),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum IdentityWorkOutcome {
    TimedOut,
    Cancelled,
    WorkerFailed,
    Port(Result<IdentityResolution, IdentityError>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum IdentityWorkStatus {
    Pending,
    Complete(IdentityWorkOutcome),
}

struct LogicalJob {
    id: IdentityJobId,
    intent: String,
    deadline: Instant,
    status: IdentityWorkStatus,
}

struct Completion {
    at: Instant,
    outcome: IdentityWorkOutcome,
}

pub(super) struct PhysicalJob {
    id: IdentityJobId,
    cancel: IdentityCancelToken,
    completion: mpsc::Receiver<Completion>,
    pub(super) worker: JoinHandle<()>,
}

pub(super) struct IdentityWork {
    pub(super) port: Arc<dyn FolderIdentityPort>,
    pub(super) physical: Option<PhysicalJob>,
    next_id: u64,
    jobs: VecDeque<LogicalJob>,
}

impl Default for IdentityWork {
    fn default() -> Self {
        Self {
            port: Arc::new(OsFolderIdentity),
            physical: None,
            next_id: 0,
            jobs: VecDeque::new(),
        }
    }
}

impl Drop for IdentityWork {
    fn drop(&mut self) {
        if let Some(physical) = &self.physical {
            physical.cancel.cancel();
        }
        // Dropping a handle detaches it. An uncooperative native call must never
        // hold Workspace alive or make its destructor wait for the OS.
    }
}

fn native_platform() -> IdentityPlatform {
    if cfg!(target_os = "linux") {
        IdentityPlatform::Linux
    } else if cfg!(target_os = "macos") {
        IdentityPlatform::MacOs
    } else {
        IdentityPlatform::Windows
    }
}

fn port_outcome(result: Result<IdentityResolution, IdentityError>) -> IdentityWorkOutcome {
    match result {
        Ok(IdentityResolution::TimedOut) => IdentityWorkOutcome::TimedOut,
        Ok(IdentityResolution::Cancelled) | Err(IdentityError::Cancelled) => {
            IdentityWorkOutcome::Cancelled
        }
        result => IdentityWorkOutcome::Port(result),
    }
}

impl Workspace {
    /// Admit only a prepared native local request. Task 4.1 adds that production
    /// preparation after a missing-favorite failure; browsing never calls it.
    #[allow(dead_code)] // Registered task 4.1 owns activation-trigger wiring.
    pub(super) fn begin_identity_resolution(
        &mut self,
        request: IdentityRequest,
    ) -> Result<IdentityJobId, IdentityAdmissionError> {
        self.poll_identity_resolution();
        let state = &mut self.folder_work.identity;
        if state.physical.is_some() {
            return Err(IdentityAdmissionError::Busy);
        }
        if request.intent.is_empty()
            || request.intent.len() > 128
            || request.intent.chars().any(char::is_control)
            || !request.recorded_path.is_absolute()
            || crate::explicit_paths::native_byte_len(request.recorded_path.as_os_str()) > 32768
        {
            return Err(IdentityAdmissionError::InvalidRequest);
        }
        state.next_id = state
            .next_id
            .checked_add(1)
            .ok_or(IdentityAdmissionError::JobIdsExhausted)?;
        let id = IdentityJobId(state.next_id);
        let budget = IdentityBudget::with_timeout(native_platform(), request.timeout);
        let deadline = self.clock.now() + budget.timeout();
        let cancel = IdentityCancelToken::new();
        let worker_cancel = cancel.clone();
        let (worker_completion, completion) = mpsc::sync_channel(1);
        let port = state.port.clone();
        let clock: Arc<dyn Clock> = self.clock.clone();
        let worker = std::thread::Builder::new()
            .name("helm-folder-identity".into())
            .spawn(move || {
                // Compute the native result before publishing to this job's
                // bounded cell. Neither side waits for a sender or receiver.
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    port_outcome(port.resolve(
                        &request.recorded_path,
                        &request.identity,
                        &budget,
                        &worker_cancel,
                    ))
                }))
                .unwrap_or(IdentityWorkOutcome::WorkerFailed);
                let finished = Completion {
                    at: clock.now(),
                    outcome,
                };
                let _ = worker_completion.try_send(finished);
            })
            .map_err(|error| IdentityAdmissionError::WorkerStart(error.kind()))?;
        state.physical = Some(PhysicalJob {
            id,
            cancel,
            completion,
            worker,
        });
        state.jobs.push_back(LogicalJob {
            id,
            intent: request.intent,
            deadline,
            status: IdentityWorkStatus::Pending,
        });
        // Keep the newest receipts. No queue of native calls is ever created.
        while state.jobs.len() > MAX_RETAINED {
            state.jobs.pop_front();
        }
        Ok(id)
    }

    #[allow(dead_code)] // Registered task 4.1 consumes this internal outcome.
    pub(super) fn identity_resolution_status(
        &mut self,
        id: IdentityJobId,
    ) -> Option<IdentityWorkStatus> {
        self.poll_identity_resolution();
        self.folder_work
            .identity
            .jobs
            .iter()
            .find(|job| job.id == id)
            .map(|job| job.status.clone())
    }

    /// Terminal bookkeeping only: preserve the physical permit until OS return.
    pub(super) fn cancel_identity_resolution(&mut self, intent: Option<&str>) -> bool {
        let state = &mut self.folder_work.identity;
        let Some(physical) = &state.physical else {
            return false;
        };
        let Some(job) = state
            .jobs
            .iter_mut()
            .find(|job| job.id == physical.id && intent.is_none_or(|intent| job.intent == intent))
        else {
            return false;
        };
        if job.status == IdentityWorkStatus::Pending {
            job.status = IdentityWorkStatus::Complete(IdentityWorkOutcome::Cancelled);
            physical.cancel.cancel();
        }
        true
    }

    /// Never wait or join under Workspace, including an already-finished thread.
    pub(super) fn poll_identity_resolution(&mut self) {
        let state = &mut self.folder_work.identity;
        let Some(physical) = &state.physical else {
            return;
        };
        // Read liveness first: a thread can publish and exit between these two
        // reads. Never mistake that race for an exited worker with no result.
        let exited = physical.worker.is_finished();
        let finished = physical.completion.try_recv().ok();
        if let Some(job) = state.jobs.iter_mut().find(|job| job.id == physical.id) {
            if job.status == IdentityWorkStatus::Pending {
                let outcome = if let Some(finished) = finished {
                    Some(if finished.at >= job.deadline {
                        IdentityWorkOutcome::TimedOut
                    } else {
                        finished.outcome
                    })
                } else if self.clock.now() >= job.deadline {
                    physical.cancel.cancel();
                    Some(IdentityWorkOutcome::TimedOut)
                } else if exited {
                    Some(IdentityWorkOutcome::WorkerFailed)
                } else {
                    None
                };
                if let Some(outcome) = outcome {
                    job.status = IdentityWorkStatus::Complete(outcome);
                }
            }
        }
        if exited {
            state.physical = None;
        }
    }
}
