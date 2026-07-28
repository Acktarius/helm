//! The queue: jobs, workers, control and progress.
//!
//! # Threading
//!
//! One worker thread per running job, with a configurable maximum that
//! defaults to **one**. Concurrent writes to a single spindle fight each
//! other, and the right default is provider-aware in a way the Phase-5
//! locations model will be able to express and nothing here can. One is the
//! honest default until then, and the field exists so raising it later is
//! configuration rather than redesign.
//!
//! Pause and cancel are an [`Control`] atomic read once per chunk, never a
//! channel and never a lock: the worker reads it while holding a write handle
//! open, and a switch that could block there would be a deadlock waiting for a
//! slow disk.
//!
//! # Events
//!
//! The engine emits invalidation-shaped events — a job id and a monotonic
//! counter, nothing else. A consumer that misses every one of them recovers by
//! querying, which is what ADR-0004 requires of anything that might one day
//! cross a socket, and what stops a progress number existing only in an event
//! nobody caught.
//!
//! The sink is an in-process callback because this boundary is a compile-time
//! link by construction. The prohibition on callbacks is about `helm-api` —
//! the wire — which sits above both this crate and its caller.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

use helm_api::JobId;
use helm_vfs::{StagingTag, VfsError, VfsProvider};

use crate::error::{OpsError, Result};
use helm_api::{ConflictDecision, ConflictPolicy, JobState};

use crate::job::{Collision, JobSpec, PlanItem};
use crate::journal::{ItemOutcome, Journal};
use crate::runner::{execute, Control, ControlState, Executed, ItemContext};

/// Lock a mutex, recovering the inner value even if a prior panic poisoned it.
///
/// The queue's own invariants do not depend on a panicking thread having
/// finished cleanly, and refusing to answer any query for the rest of the
/// process because one item panicked would be a worse failure than the one
/// that caused it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How far a job has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Progress {
    pub items_done: u64,
    pub items_total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
}

impl Progress {
    /// Add another job's progress to this one, saturating.
    ///
    /// Saturating rather than wrapping: an aggregate that wrapped would make a
    /// progress bar run backwards, and this crate denies panics.
    fn add(&mut self, other: &Progress) {
        self.items_done = self.items_done.saturating_add(other.items_done);
        self.items_total = self.items_total.saturating_add(other.items_total);
        self.bytes_done = self.bytes_done.saturating_add(other.bytes_done);
        self.bytes_total = self.bytes_total.saturating_add(other.bytes_total);
    }
}

/// One item that did not succeed, and why.
#[derive(Debug, Clone)]
pub struct ItemFailure {
    pub path: String,
    pub error: VfsError,
}

/// A bounded window over a job's recorded failures.
///
/// ADR-0002 applies to jobs exactly as it does to listings: a job over a
/// hundred thousand entries must not be able to answer a query with a hundred
/// thousand entries. `total` is reported separately so a caller can page and
/// still show a count.
#[derive(Debug, Clone)]
pub struct FailureWindow {
    pub failures: Vec<ItemFailure>,
    pub total: u64,
}

/// Everything a caller can learn about one job in a bounded payload.
#[derive(Debug, Clone)]
pub struct JobSummary {
    pub id: JobId,
    pub verb: &'static str,
    pub state: JobState,
    pub progress: Progress,
    /// Monotonic, bumped on every observable change. A consumer compares it
    /// with the last one it saw to know whether its view is stale.
    pub generation: u64,
    /// How many items failed. The failures themselves come through
    /// [`Engine::failures`], which is windowed.
    pub failure_count: u64,
    /// How many items the policy deliberately left alone.
    pub skipped: u64,
    /// The collision this job is parked on, if it is parked.
    pub parked_on: Option<(String, Collision)>,
}

/// What the engine tells its caller. Identity and staleness, nothing more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobEvent {
    pub job: JobId,
    pub generation: u64,
}

struct JobRecord {
    spec: JobSpec,
    items: Vec<PlanItem>,
    /// Index of the next item to attempt. The checkpoint, and the only thing
    /// resume needs to know.
    cursor: usize,
    state: JobState,
    control: Control,
    progress: Progress,
    failures: Vec<ItemFailure>,
    skipped: u64,
    parked_on: Option<(String, Collision)>,
    /// A decision that applies to the next item only, then clears.
    once: Option<ConflictDecision>,
    /// A decision that applies to every remaining collision in this job.
    ///
    /// Scoped to the job on purpose: "apply to all" means all of *this*
    /// operation, not everything the queue does afterwards, and it does not
    /// reach back to items already resolved.
    for_the_rest: Option<ConflictDecision>,
    generation: u64,
    /// True while a worker thread is executing this job, so a resume does not
    /// start a second one.
    running: bool,
}

impl JobRecord {
    /// Rebuild a record from what the journal remembered.
    fn recovered(job: crate::journal::RecoveredJob) -> Self {
        let items_total = job.items.len() as u64;
        let bytes_total = job
            .items
            .iter()
            .fold(0u64, |sum, item| sum.saturating_add(item.bytes()));
        let mut failures = Vec::new();
        for _ in 0..job.failures {
            failures.push(ItemFailure {
                path: String::new(),
                error: VfsError::Other {
                    message: "recorded before the restart".to_owned(),
                },
            });
        }
        // A job whose paths could not be written down faithfully is not
        // resumed. Acting on a *nearly* right path is worse than not acting.
        let state = if job.state.is_terminal() {
            job.state
        } else if job.exact {
            JobState::Queued
        } else {
            JobState::Failed
        };
        Self {
            spec: JobSpec {
                request: job.request,
                conflict_policy: job.conflict,
                error_policy: job.error,
            },
            items: job.items,
            cursor: job.cursor,
            state,
            control: Control::default(),
            progress: Progress {
                items_done: job.items_done,
                items_total,
                bytes_done: job.bytes_done,
                bytes_total,
            },
            failures,
            skipped: job.skipped,
            parked_on: None,
            once: None,
            for_the_rest: job.for_the_rest,
            generation: 1,
            running: false,
        }
    }

    fn summary(&self, id: JobId) -> JobSummary {
        JobSummary {
            id,
            verb: self.spec.request.verb(),
            state: self.state,
            progress: self.progress,
            generation: self.generation,
            failure_count: self.failures.len() as u64,
            skipped: self.skipped,
            parked_on: self.parked_on.clone(),
        }
    }

    /// The terminal state this job's outcome deserves.
    fn settle(&self) -> JobState {
        if self.failures.is_empty() && self.skipped == 0 {
            JobState::Completed
        } else {
            JobState::CompletedWithErrors
        }
    }
}

struct Shared {
    provider: Arc<dyn VfsProvider + Send + Sync>,
    jobs: Mutex<BTreeMap<u64, JobRecord>>,
    /// Signalled whenever any job changes state, so [`Engine::wait`] does not
    /// have to poll.
    changed: Condvar,
    next_id: AtomicU64,
    sink: Box<dyn Fn(JobEvent) + Send + Sync>,
    max_concurrent: usize,
    /// The durable record, if this queue has one.
    ///
    /// Behind its own mutex rather than inside the jobs lock: an fsync takes
    /// milliseconds, and holding the queue lock across one would make every
    /// query wait on a disk.
    journal: Mutex<Option<Journal>>,
}

/// Write a record, and treat failure as fatal to the job it describes.
///
/// An item executed without a durable record is an item recovery cannot clean
/// up, which turns a full disk into exactly the orphan the journal exists to
/// prevent. So the engine stops rather than proceeding un-journaled.
fn journal_write(
    shared: &Arc<Shared>,
    write: impl FnOnce(&mut Journal) -> Result<()>,
) -> Result<()> {
    let mut slot = lock(&shared.journal);
    match slot.as_mut() {
        Some(journal) => write(journal),
        None => Ok(()),
    }
}

impl Shared {
    /// Bump a job's generation and tell the caller. Must be called with the
    /// jobs lock held; the sink runs after it is released.
    fn touch(self: &Arc<Self>, jobs: &mut BTreeMap<u64, JobRecord>, id: u64) -> Option<JobEvent> {
        let record = jobs.get_mut(&id)?;
        record.generation += 1;
        Some(JobEvent {
            job: JobId::new(id),
            generation: record.generation,
        })
    }
}

/// The operation queue.
pub struct Engine {
    shared: Arc<Shared>,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("jobs", &lock(&self.shared.jobs).len())
            .finish_non_exhaustive()
    }
}

impl Engine {
    /// Build an engine over `provider`, reporting changes to `sink`.
    pub fn new(
        provider: Arc<dyn VfsProvider + Send + Sync>,
        sink: impl Fn(JobEvent) + Send + Sync + 'static,
    ) -> Self {
        Self {
            shared: Arc::new(Shared {
                provider,
                jobs: Mutex::new(BTreeMap::new()),
                changed: Condvar::new(),
                next_id: AtomicU64::new(1),
                sink: Box::new(sink),
                max_concurrent: 1,
                journal: Mutex::new(None),
            }),
        }
    }

    /// Build an engine over an already-opened [`Journal`], recovering whatever
    /// a previous run left in it.
    ///
    /// The journal arrives constructed rather than as a path: `journal.rs` is
    /// the only module licensed to touch a real filesystem, and a constructor
    /// here taking `AsRef<Path>` would spread that licence to the engine.
    ///
    /// Recovery happens here, before any worker starts: staging artefacts left
    /// by a killed process are discarded, jobs that were mid-flight are put
    /// back where they stopped, and a job whose paths could not be recorded
    /// faithfully is failed rather than resumed against a name that might not
    /// be the one it meant.
    ///
    /// # Errors
    ///
    /// [`OpsError::Journal`] if the journal cannot be read or is not one.
    pub fn open(
        provider: Arc<dyn VfsProvider + Send + Sync>,
        mut journal: Journal,
        sink: impl Fn(JobEvent) + Send + Sync + 'static,
    ) -> Result<Self> {
        let recovered = journal.take_recovered();

        let mut jobs = BTreeMap::new();
        for job in recovered.jobs {
            // Whatever the kill left is removed before anything runs. The
            // provider knows how it stages; the engine supplies the one fact
            // it cannot have — that this write is no longer in flight.
            for (dest, tag) in &job.in_flight {
                if let Ok(tag) = StagingTag::new(tag.clone()) {
                    let _ = provider.discard_incomplete(dest, &tag);
                }
            }
            jobs.insert(job.id.get(), JobRecord::recovered(job));
        }

        let engine = Self {
            shared: Arc::new(Shared {
                provider,
                jobs: Mutex::new(jobs),
                changed: Condvar::new(),
                next_id: AtomicU64::new(recovered.last_id + 1),
                sink: Box::new(sink),
                max_concurrent: 1,
                journal: Mutex::new(Some(journal)),
            }),
        };
        Ok(engine)
    }

    /// Start whatever recovery put back in the queue.
    ///
    /// Separate from [`Self::open`] so a caller can inspect the recovered
    /// queue — or decide not to resume it at all — before work begins. A
    /// restart that started copying before anyone could look would be a
    /// surprising thing for a file manager to do.
    pub fn resume_recovered(&self) {
        self.start_ready();
    }

    /// How many jobs may run at once. Default 1 — see the module docs.
    pub fn with_max_concurrent(mut self, max: usize) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.max_concurrent = max.max(1);
        }
        self
    }

    /// Scan `spec` and queue it. Returns as soon as the job is accepted; the
    /// work happens on a worker thread.
    ///
    /// # Errors
    ///
    /// [`OpsError::InvalidRequest`] if the request cannot mean anything. The
    /// job is not queued and nothing was touched.
    pub fn submit(&self, spec: JobSpec) -> Result<JobId> {
        let plan = crate::plan::scan(&*self.shared.provider, &spec)?;
        let id = self.shared.next_id.fetch_add(1, Ordering::Relaxed);

        let record = JobRecord {
            progress: Progress {
                items_done: 0,
                items_total: plan.item_count(),
                bytes_done: 0,
                bytes_total: plan.total_bytes(),
            },
            // Scan failures are the job's failures: a source that could not be
            // read is work the job will not do, and hiding it until the run
            // finished would make an incomplete copy look clean.
            failures: plan
                .scan_errors()
                .iter()
                .map(|err| ItemFailure {
                    path: err.path.display(),
                    error: err.error.clone(),
                })
                .collect(),
            items: plan.items().to_vec(),
            spec,
            cursor: 0,
            state: JobState::Queued,
            control: Control::default(),
            skipped: 0,
            parked_on: None,
            once: None,
            for_the_rest: None,
            generation: 1,
            running: false,
        };

        journal_write(&self.shared, |journal| {
            journal.submitted(
                JobId::new(id),
                &record.spec.request,
                record.spec.conflict_policy,
                record.spec.error_policy,
                &record.items,
            )
        })?;

        let mut jobs = lock(&self.shared.jobs);
        jobs.insert(id, record);
        drop(jobs);

        self.emit(JobEvent {
            job: JobId::new(id),
            generation: 1,
        });
        self.start_ready();
        Ok(JobId::new(id))
    }

    /// Ask a running job to stop at the next boundary. Resumable.
    pub fn pause(&self, id: JobId) -> Result<()> {
        self.with_control(id, Control::pause)
    }

    /// Let a paused job continue from where it stopped.
    pub fn resume(&self, id: JobId) -> Result<()> {
        {
            let mut jobs = lock(&self.shared.jobs);
            let record = jobs
                .get_mut(&id.get())
                .ok_or_else(|| Self::unknown_job(id))?;
            if record.state != JobState::Paused {
                return Err(OpsError::InvalidRequest {
                    message: format!("{id} is {:?}, not paused", record.state),
                });
            }
            record.control.resume();
            record.state = JobState::Queued;
        }
        self.start_ready();
        Ok(())
    }

    /// Settle the collision a job is parked on and let it continue.
    ///
    /// `apply_to_all` binds every *later* collision in this job to the same
    /// decision. It does not reach other jobs, and it does not reach back to
    /// items already resolved.
    ///
    /// # Errors
    ///
    /// [`OpsError::InvalidRequest`] if the job does not exist or is not parked
    /// — answering a question nobody asked is a caller bug, and silently
    /// accepting it would hide a frontend that had lost track of which job it
    /// was talking about.
    pub fn resolve_conflict(
        &self,
        id: JobId,
        decision: ConflictDecision,
        apply_to_all: bool,
    ) -> Result<()> {
        {
            let mut jobs = lock(&self.shared.jobs);
            let record = jobs
                .get_mut(&id.get())
                .ok_or_else(|| Self::unknown_job(id))?;
            if record.state != JobState::AwaitingDecision {
                return Err(OpsError::InvalidRequest {
                    message: format!("{id} is {:?}, not awaiting a decision", record.state),
                });
            }
            if apply_to_all {
                record.for_the_rest = Some(decision);
            } else {
                record.once = Some(decision);
            }
            record.parked_on = None;
            record.state = JobState::Queued;
        }
        journal_write(&self.shared, |journal| {
            journal.resolved(id, decision, apply_to_all)
        })?;
        self.start_ready();
        Ok(())
    }

    /// Stop a job for good. Items already completed stay completed.
    pub fn cancel(&self, id: JobId) -> Result<()> {
        self.with_control(id, Control::cancel)?;
        // A job that never started has no worker to notice, so settle it here.
        let event = {
            let mut jobs = lock(&self.shared.jobs);
            let record = jobs
                .get_mut(&id.get())
                .ok_or_else(|| Self::unknown_job(id))?;
            if record.running || record.state.is_terminal() {
                None
            } else {
                record.state = JobState::Cancelled;
                self.shared.touch(&mut jobs, id.get())
            }
        };
        if let Some(event) = event {
            self.emit(event);
            self.shared.changed.notify_all();
            self.start_ready();
        }
        Ok(())
    }

    /// One job's state, in a bounded payload.
    pub fn job(&self, id: JobId) -> Option<JobSummary> {
        lock(&self.shared.jobs)
            .get(&id.get())
            .map(|record| record.summary(id))
    }

    /// Every job the queue holds, oldest first.
    pub fn jobs(&self) -> Vec<JobSummary> {
        lock(&self.shared.jobs)
            .iter()
            .map(|(id, record)| record.summary(JobId::new(*id)))
            .collect()
    }

    /// A bounded window over one job's failures.
    pub fn failures(&self, id: JobId, offset: u64, len: u32) -> Option<FailureWindow> {
        let jobs = lock(&self.shared.jobs);
        let record = jobs.get(&id.get())?;
        let total = record.failures.len() as u64;
        let start = offset.min(total) as usize;
        let end = (start + len as usize).min(record.failures.len());
        Some(FailureWindow {
            failures: record.failures[start..end].to_vec(),
            total,
        })
    }

    /// Progress across every job that is not finished.
    ///
    /// Terminal jobs are excluded: an aggregate that kept counting yesterday's
    /// completed copies would climb forever and mean nothing.
    pub fn aggregate(&self) -> Progress {
        let mut total = Progress::default();
        for record in lock(&self.shared.jobs).values() {
            if !record.state.is_terminal() {
                total.add(&record.progress);
            }
        }
        total
    }

    /// Block until `id` stops moving on its own, and report the state it
    /// stopped in.
    ///
    /// Returns `None` for a job that does not exist. Terminal states are the
    /// obvious answer; [`JobState::AwaitingDecision`] and
    /// [`JobState::Paused`] are the other two, because neither ever settles
    /// without the caller doing something — and waiting forever on a job that
    /// is waiting for *you* is a hang, not a wait.
    ///
    /// Learned the hard way: a mutation that let a cancel fail to land turned
    /// a failing assertion into an unbounded hang, which is a far worse way to
    /// find out.
    pub fn wait(&self, id: JobId) -> Option<JobState> {
        let mut jobs = lock(&self.shared.jobs);
        loop {
            let state = jobs.get(&id.get())?.state;
            if state.is_terminal()
                || state == JobState::AwaitingDecision
                || state == JobState::Paused
            {
                return Some(state);
            }
            jobs = self
                .shared
                .changed
                .wait(jobs)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn unknown_job(id: JobId) -> OpsError {
        OpsError::InvalidRequest {
            message: format!("no such job: {id}"),
        }
    }

    fn with_control(&self, id: JobId, apply: impl Fn(&Control)) -> Result<()> {
        let jobs = lock(&self.shared.jobs);
        let record = jobs.get(&id.get()).ok_or_else(|| Self::unknown_job(id))?;
        apply(&record.control);
        Ok(())
    }

    fn emit(&self, event: JobEvent) {
        (self.shared.sink)(event);
    }

    /// Start workers for queued jobs while under the concurrency cap.
    fn start_ready(&self) {
        loop {
            let next = {
                let jobs = lock(&self.shared.jobs);
                let running = jobs.values().filter(|record| record.running).count();
                if running >= self.shared.max_concurrent {
                    return;
                }
                jobs.iter()
                    .find(|(_, record)| record.state == JobState::Queued && !record.running)
                    .map(|(id, _)| *id)
            };
            let Some(id) = next else { return };

            {
                let mut jobs = lock(&self.shared.jobs);
                match jobs.get_mut(&id) {
                    Some(record) if record.state == JobState::Queued && !record.running => {
                        record.running = true;
                        record.state = JobState::Running;
                    }
                    // Somebody else claimed it between the two locks.
                    _ => continue,
                }
            }

            let shared = Arc::clone(&self.shared);
            thread::spawn(move || run_job(shared, id));
        }
    }
}

impl Drop for Engine {
    /// Ask every job to stop.
    ///
    /// Workers hold their own `Arc<Shared>`, so they finish the item they are
    /// on and exit rather than being killed mid-write — which is what keeps a
    /// dropped engine from leaving a staging artefact behind. Cancelling is
    /// what makes that "the item they are on" rather than "the whole plan".
    fn drop(&mut self) {
        for record in lock(&self.shared.jobs).values() {
            record.control.cancel();
        }
    }
}

/// One job's worker.
fn run_job(shared: Arc<Shared>, id: u64) {
    loop {
        // Take the next item and the control state together, then release the
        // lock: executing an item can take minutes, and holding the queue lock
        // across it would make every query wait for a copy.
        let taken = {
            let jobs = lock(&shared.jobs);
            let Some(record) = jobs.get(&id) else {
                return;
            };
            match record.control.state() {
                ControlState::Run => record
                    .items
                    .get(record.cursor)
                    .cloned()
                    .map(|item| (item, effective_policy(record), record.cursor)),
                _ => None,
            }
        };

        let Some((item, policy, cursor)) = taken else {
            finish(&shared, id);
            return;
        };

        // A guarded item — the removal half of a cross-device move — runs only
        // if the copy phase was clean. Checked here rather than in the runner
        // because only the queue knows what the job has done so far.
        let guard_blocked = {
            let jobs = lock(&shared.jobs);
            jobs.get(&id).is_some_and(|record| {
                item.is_guarded() && !(record.failures.is_empty() && record.skipped == 0)
            })
        };

        let outcome = if guard_blocked {
            Executed::Skipped
        } else {
            let control = {
                let jobs = lock(&shared.jobs);
                match jobs.get(&id) {
                    Some(record) => record.control.clone(),
                    None => return,
                }
            };
            // The ordering the whole recovery story rests on: the tag is
            // durable *before* the handle that creates the staging artefact
            // exists. Recorded afterwards, there would be a window in which
            // the artefact is on disk and nothing names it — and that window
            // is exactly where a crash lands.
            let tag = staging_tag_for(id, cursor);
            if let Some(tag) = tag.as_ref() {
                let journaled = journal_write(&shared, |journal| {
                    journal.starting(JobId::new(id), cursor, tag.as_str(), item.target())
                });
                if let Err(err) = journaled {
                    fail_job(&shared, id, &err);
                    return;
                }
            }
            let announced = Arc::new(Mutex::new(0u64));
            let sink = {
                let shared = Arc::clone(&shared);
                let announced = Arc::clone(&announced);
                move |bytes: u64| {
                    let delta = {
                        let mut last = lock(&announced);
                        let delta = bytes.saturating_sub(*last);
                        *last = bytes;
                        delta
                    };
                    let event = {
                        let mut jobs = lock(&shared.jobs);
                        if let Some(record) = jobs.get_mut(&id) {
                            record.progress.bytes_done =
                                record.progress.bytes_done.saturating_add(delta);
                        }
                        shared.touch(&mut jobs, id)
                    };
                    if let Some(event) = event {
                        (shared.sink)(event);
                    }
                }
            };
            execute(
                &item,
                &ItemContext {
                    provider: &*shared.provider,
                    policy,
                    control,
                    progress: Some(&sink),
                    staging_tag: tag,
                },
            )
        };

        // Fold the outcome back into the record. This is the checkpoint: the
        // item boundary, which is where the provider's atomic publish already
        // makes "done" a durable fact (ADR-0012).
        let mut checkpoint: Option<(ItemOutcome, u64)> = None;
        let mut expanded: Option<Vec<PlanItem>> = None;
        let (event, stop) = {
            let mut jobs = lock(&shared.jobs);
            let Some(record) = jobs.get_mut(&id) else {
                return;
            };
            let mut stop = false;
            // The one-shot decision belongs to the item that has just run,
            // whatever became of it. Leaving it set would silently answer the
            // *next* collision with a decision the caller made about a
            // different file.
            record.once = None;
            match outcome {
                Executed::Done { bytes } => {
                    checkpoint = Some((ItemOutcome::Done, bytes));
                    record.cursor += 1;
                    record.progress.items_done += 1;
                    // The within-item sink already counted this item's bytes.
                    // Top up only the remainder, so a file smaller than one
                    // progress step is still counted and a larger one is not
                    // counted twice.
                    record.progress.bytes_done = record
                        .progress
                        .bytes_done
                        .saturating_add(unannounced_remainder(bytes));
                }
                Executed::Skipped => {
                    checkpoint = Some((ItemOutcome::Skipped, 0));
                    record.cursor += 1;
                    record.skipped += 1;
                    record.progress.items_done += 1;
                }
                Executed::Failed(error) => {
                    checkpoint = Some((ItemOutcome::Failed, 0));
                    record.cursor += 1;
                    record.progress.items_done += 1;
                    record.failures.push(ItemFailure {
                        path: item.target().display(),
                        error,
                    });
                    if record.spec.error_policy == helm_api::ErrorPolicy::Stop {
                        record.state = JobState::Failed;
                        stop = true;
                    }
                }
                Executed::Parked(collision) => {
                    record.state = JobState::AwaitingDecision;
                    record.parked_on = Some((item.target().display(), collision));
                    stop = true;
                }
                Executed::Expanded(items) => {
                    expanded = Some(items.clone());
                    let at = record.cursor;
                    let added = items.len();
                    record.items.splice(at..=at, items);
                    record.progress.items_total = record
                        .progress
                        .items_total
                        .saturating_add(added as u64)
                        .saturating_sub(1);
                    record.progress.bytes_total = record
                        .items
                        .iter()
                        .fold(0u64, |sum, item| sum.saturating_add(item.bytes()));
                }
                // Neither consumed nor recorded: a resumed job redoes this
                // item from the start, which is what an item-boundary
                // checkpoint means.
                Executed::Interrupted => {}
            }
            let event = shared.touch(&mut jobs, id);
            (event, stop)
        };

        if let Some((outcome, bytes)) = checkpoint {
            if let Err(err) = journal_write(&shared, |journal| {
                journal.finished(JobId::new(id), cursor, outcome, bytes)
            }) {
                fail_job(&shared, id, &err);
                return;
            }
        }
        if let Some(items) = expanded {
            if let Err(err) = journal_write(&shared, |journal| {
                journal.expanded(JobId::new(id), cursor, &items)
            }) {
                fail_job(&shared, id, &err);
                return;
            }
        }

        if let Some(event) = event {
            (shared.sink)(event);
        }
        shared.changed.notify_all();
        if stop {
            mark_stopped(&shared, id);
            return;
        }
    }
}

/// The journal refused a record, so the job it describes stops.
fn fail_job(shared: &Arc<Shared>, id: u64, err: &OpsError) {
    let event = {
        let mut jobs = lock(&shared.jobs);
        if let Some(record) = jobs.get_mut(&id) {
            record.running = false;
            record.state = JobState::Failed;
            record.failures.push(ItemFailure {
                path: String::new(),
                error: VfsError::Other {
                    message: err.to_string(),
                },
            });
        }
        shared.touch(&mut jobs, id)
    };
    if let Some(event) = event {
        (shared.sink)(event);
    }
    shared.changed.notify_all();
    start_next(shared);
}

/// The policy this job's next item runs under.
///
/// A one-shot decision wins over an apply-to-all one, which wins over the
/// policy the job was submitted with. The order matters: a caller that answers
/// one collision individually after having said "apply to all" means the
/// individual answer, and reading it the other way round would make the more
/// specific instruction the one that is ignored.
fn effective_policy(record: &JobRecord) -> ConflictPolicy {
    record
        .once
        .or(record.for_the_rest)
        .map_or(record.spec.conflict_policy, ConflictDecision::as_policy)
}

/// How many of an item's bytes the within-item sink did *not* already report.
///
/// The sink announces in whole [`crate::PROGRESS_STEP`] units as bytes
/// accumulate, so what is left when the item completes is the remainder.
/// Named rather than inlined because "why is this a modulo" is the first
/// question anyone reading the byte accounting will have.
fn unannounced_remainder(bytes: u64) -> u64 {
    bytes % crate::PROGRESS_STEP
}

/// The job ran out of items, or control told it to stop.
fn finish(shared: &Arc<Shared>, id: u64) {
    // Decide the outcome, make it durable, *then* let anyone see it. The other
    // order leaves a window in which `wait` has returned a terminal state that
    // the journal does not yet know about — harmless for recovery, which would
    // simply find every item done, but it makes "the journal says what
    // happened" a claim with a race in it.
    let settled = {
        let jobs = lock(&shared.jobs);
        let Some(record) = jobs.get(&id) else {
            return;
        };
        match record.control.state() {
            ControlState::Cancelled => JobState::Cancelled,
            ControlState::Paused => JobState::Paused,
            ControlState::Run => record.settle(),
        }
    };
    if settled.is_terminal() {
        let _ = journal_write(shared, |journal| journal.terminal(JobId::new(id), settled));
    }
    let event = {
        let mut jobs = lock(&shared.jobs);
        let Some(record) = jobs.get_mut(&id) else {
            return;
        };
        record.running = false;
        record.state = settled;
        shared.touch(&mut jobs, id)
    };
    if let Some(event) = event {
        (shared.sink)(event);
    }
    shared.changed.notify_all();
    start_next(shared);
}

/// The job stopped in a state the worker already set (parked, or failed under
/// a stop-on-error policy).
fn mark_stopped(shared: &Arc<Shared>, id: u64) {
    {
        let mut jobs = lock(&shared.jobs);
        if let Some(record) = jobs.get_mut(&id) {
            record.running = false;
        }
    }
    shared.changed.notify_all();
    start_next(shared);
}

/// Start the next queued job, now that a slot is free.
fn start_next(shared: &Arc<Shared>) {
    let next = {
        let jobs = lock(&shared.jobs);
        let running = jobs.values().filter(|record| record.running).count();
        if running >= shared.max_concurrent {
            return;
        }
        jobs.iter()
            .find(|(_, record)| record.state == JobState::Queued && !record.running)
            .map(|(id, _)| *id)
    };
    let Some(id) = next else { return };
    {
        let mut jobs = lock(&shared.jobs);
        match jobs.get_mut(&id) {
            Some(record) if record.state == JobState::Queued && !record.running => {
                record.running = true;
                record.state = JobState::Running;
            }
            _ => return,
        }
    }
    let shared = Arc::clone(shared);
    thread::spawn(move || run_job(shared, id));
}

/// The tag this item's staging artefact carries, so a killed process leaves
/// something recovery can find.
///
/// Derived from the job and the item index, which makes it deterministic: a
/// resumed job computes the same tag for the same item, and group 6 can
/// journal it before the write begins rather than reading it back afterwards.
fn staging_tag_for(job: u64, item: usize) -> Option<StagingTag> {
    StagingTag::new(format!("j{job}-i{item}")).ok()
}
