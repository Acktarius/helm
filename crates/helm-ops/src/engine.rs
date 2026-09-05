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
use helm_platform::trash::{OsTrash, Trash};
use helm_vfs::{StagingTag, UndoBackupTag, VfsError, VfsProvider};

use crate::error::{OpsError, Result};
use helm_api::{ConflictDecision, ConflictPolicy, JobState};

use crate::job::{JobRequest, JobSpec, PlanItem};
use crate::journal::{BackupState, ItemOutcome, Journal, RecoveredBackup, RecoveredUndo};
use crate::runner::{
    execute, execute_pack_members, pack_batch_end, BackupCheckpoint, Control, ControlState,
    Executed, ItemContext, ItemMutation, OverwriteBackupContext,
};
use crate::{
    execute_reverse_item_with_trash, plan_reversal, preflight_reverse_plan_with_trash,
    ReverseExecutionMode, ReverseItemOutcome, ReversePlan, ReversePlanItem, ReversePreflightError,
    ReverseRefusal,
};
use crate::{
    BackupOwnership, EffectPath, ProviderIdentity, UndoEffect, UndoOrigin, UndoReceipt,
    UndoUnavailable,
};

/// Largest copy Helm will stream solely to derive a durable undo proof.
///
/// This is one generic-copy buffer. Small files keep useful copy undo without
/// a meaningful throughput penalty; larger files keep the provider's native
/// copy path and become an explicit undo barrier when that path cannot return
/// a native proof. We never reread a large destination just to make it
/// undoable.
const UNDO_PROOF_STREAM_LIMIT_BYTES: u64 = 64 * 1024;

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
    pub parked_on: Option<crate::ParkedConflict>,
    /// True when this job reopened from the journal and still needs an
    /// explicit [`Engine::resume_recovered_job`] (or bulk
    /// [`Engine::resume_recovered`]) before [`start_next`] may pick it up.
    /// Fresh submissions are never awaiting resume.
    pub awaiting_resume: bool,
}

/// What the engine tells its caller. Identity and staleness, nothing more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobEvent {
    pub job: JobId,
    pub generation: u64,
}

/// Semantic undo facts captured from items that actually mutated storage.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JobUndoFacts {
    effects: Vec<crate::UndoEffect>,
    unavailable_reasons: Vec<String>,
}

/// Bounded, user-facing identity of the operation in the global undo slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineUndoDescriptor {
    source_job_id: JobId,
    origin: UndoOrigin,
    submission_sequence: u64,
}

impl EngineUndoDescriptor {
    pub fn source_job_id(self) -> JobId {
        self.source_job_id
    }

    pub fn origin(self) -> UndoOrigin {
        self.origin
    }

    pub fn submission_sequence(self) -> u64 {
        self.submission_sequence
    }
}

/// Current engine-owned global undo state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineUndoStatus {
    Empty,
    Busy,
    Ready(EngineUndoDescriptor),
    Unavailable(UndoUnavailable),
}

impl JobUndoFacts {
    pub fn effects(&self) -> &[crate::UndoEffect] {
        &self.effects
    }

    pub fn unavailable_reasons(&self) -> &[String] {
        &self.unavailable_reasons
    }
}

struct JobRecord {
    needs_scan: bool,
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
    parked_on: Option<crate::ParkedConflict>,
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
    /// Recovered from the journal and not yet armed by ResumeRecovered.
    ///
    /// Without this, the first explicitly resumed sibling that parks would
    /// let [`start_next`] start every other recovered Queued job — defeating
    /// show-and-wait and racing CLI/`ResumeRecovered` loops that arm ids one
    /// at a time while an earlier worker is already running.
    awaiting_resume: bool,
    undo_facts: JobUndoFacts,
    /// Present only for an engine-created undo job.
    reverse_items: Option<Vec<ReversePlanItem>>,
}

impl JobRecord {
    /// Rebuild a record from what the journal remembered.
    fn recovered(mut job: crate::journal::RecoveredJob) -> Self {
        if job.deferred_scan {
            job.items.clear();
        }
        let items_total = if job.reverse_items.is_empty() {
            job.items.len() as u64
        } else {
            job.reverse_items.len() as u64
        };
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
            needs_scan: job.deferred_scan,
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
            // Non-terminal recoveries wait for an explicit resume command.
            awaiting_resume: !state.is_terminal(),
            undo_facts: JobUndoFacts {
                effects: job.undo_effects,
                unavailable_reasons: job.undo_unavailable_reasons,
            },
            reverse_items: (!job.reverse_items.is_empty()).then_some(job.reverse_items),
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
            awaiting_resume: self.awaiting_resume,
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
    provider_identity: Option<ProviderIdentity>,
    /// Whether the provider minted an identity when this engine was opened.
    ///
    /// Such providers can change the storage namespace behind a shared
    /// facade (for example, a mutable mount table), so every undo-sensitive
    /// path must keep comparing the live token with the configured one.
    require_live_provider_identity: bool,
    /// Platform trash port for [`crate::ItemAction::Trash`] items.
    trash: Arc<dyn Trash>,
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
    /// Exact obsolete backups still awaiting a durable cleanup completion.
    pending_backup_cleanups: Mutex<Vec<BackupOwnership>>,
    /// Last actionable refusal for each pending cleanup.
    backup_cleanup_failures: Mutex<Vec<BackupCleanupFailure>>,
    /// Exact backup facts known from durable ownership checkpoints.
    known_backups: Mutex<Vec<RecoveredBackup>>,
    /// Durable slot payload. Active jobs are overlaid as [`EngineUndoStatus::Busy`].
    undo_slot: Mutex<RecoveredUndo>,
    /// Serializes ordinary and undo submission through their active-state check.
    submission_lock: Mutex<()>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProviderIdentityIssue {
    Unconfigured,
    Changed,
}

impl ProviderIdentityIssue {
    fn reason(self) -> &'static str {
        match self {
            Self::Unconfigured => "Undo requires a stable storage identity",
            Self::Changed => "Storage locations changed since this action",
        }
    }
}

/// Return the configured identity only while it still names the provider's
/// live storage namespace.
///
/// Providers used by tests and third parties may receive an explicit identity
/// without implementing `stable_undo_identity`; that remains supported. Once
/// a provider has minted a live token, however, losing or changing it must
/// fail closed because paths may now route to different storage.
fn validated_provider_identity(
    shared: &Shared,
) -> std::result::Result<&ProviderIdentity, ProviderIdentityIssue> {
    let configured = shared
        .provider_identity
        .as_ref()
        .ok_or(ProviderIdentityIssue::Unconfigured)?;
    match shared.provider.stable_undo_identity() {
        Some(live) if live != configured.as_str() => Err(ProviderIdentityIssue::Changed),
        Some(_) => Ok(configured),
        None if shared.require_live_provider_identity => Err(ProviderIdentityIssue::Changed),
        None => Ok(configured),
    }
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

fn remember_backup_checkpoint(
    shared: &Arc<Shared>,
    state: BackupCheckpoint,
    ownership: &BackupOwnership,
) {
    let mut backups = lock(&shared.known_backups);
    match state {
        BackupCheckpoint::Owned => {
            backups.retain(|backup| {
                backup.ownership.source_job_id() != ownership.source_job_id()
                    || backup.ownership.item_index() != ownership.item_index()
            });
            backups.push(RecoveredBackup {
                ownership: ownership.clone(),
                state: BackupState::Recorded,
            });
        }
        BackupCheckpoint::Stashed | BackupCheckpoint::Published => {
            if let Some(backup) = backups
                .iter_mut()
                .find(|backup| backup.ownership == *ownership)
            {
                if state == BackupCheckpoint::Stashed {
                    backup.state = BackupState::Stashed;
                } else if backup.state == BackupState::Stashed {
                    backup.state = BackupState::Published;
                }
            }
        }
    }
}

fn bind_item_mutations(
    provider_identity: std::result::Result<&ProviderIdentity, ProviderIdentityIssue>,
    mutations: Vec<ItemMutation>,
) -> JobUndoFacts {
    let mut facts = JobUndoFacts::default();
    for mutation in mutations {
        let identity = match provider_identity {
            Ok(identity) => identity.clone(),
            Err(issue) => {
                let path = match &mutation {
                    ItemMutation::Created { target, .. }
                    | ItemMutation::Replaced { target, .. } => target,
                    ItemMutation::Relocated { to, .. } => to,
                    ItemMutation::Trashed { original, .. } => original,
                    ItemMutation::Irreversible { reason } => {
                        facts.unavailable_reasons.push(reason.clone());
                        continue;
                    }
                };
                facts.unavailable_reasons.push(format!(
                    "{} changed, but {}",
                    path.display(),
                    issue.reason().to_lowercase()
                ));
                continue;
            }
        };
        let effect = match mutation {
            ItemMutation::Created { target, proof } => crate::UndoEffect::Created {
                target: EffectPath::new(identity, target),
                proof,
            },
            ItemMutation::Relocated {
                from,
                to,
                identity: relocation_identity,
            } => crate::UndoEffect::Relocated {
                from: EffectPath::new(identity.clone(), from),
                to: EffectPath::new(identity, to),
                identity: relocation_identity,
            },
            ItemMutation::Replaced {
                target,
                backup,
                proof,
            } => {
                let target = EffectPath::new(identity, target);
                if backup.destination() != &target {
                    facts.unavailable_reasons.push(format!(
                        "replacement backup ownership does not match {}",
                        target.path().display()
                    ));
                    continue;
                }
                crate::UndoEffect::Replaced {
                    target,
                    backup,
                    proof,
                }
            }
            ItemMutation::Trashed { original, receipt } => crate::UndoEffect::Trashed {
                original: EffectPath::new(identity, original),
                receipt,
            },
            ItemMutation::Irreversible { reason } => {
                facts.unavailable_reasons.push(reason);
                continue;
            }
        };
        facts.effects.push(effect);
    }
    facts
}

#[derive(Clone)]
struct UndoCandidate {
    source_job_id: JobId,
    origin: UndoOrigin,
    submission_sequence: u64,
    facts: JobUndoFacts,
}

fn undo_origin(request: &crate::JobRequest) -> Option<UndoOrigin> {
    match request {
        crate::JobRequest::Copy { .. } => Some(UndoOrigin::Copy),
        crate::JobRequest::Move { .. } => Some(UndoOrigin::Move),
        crate::JobRequest::Delete { .. } => Some(UndoOrigin::PermanentDelete),
        crate::JobRequest::Trash { .. } => Some(UndoOrigin::Trash),
        crate::JobRequest::Rename { .. } => Some(UndoOrigin::Rename),
        crate::JobRequest::MultiRename { .. } => Some(UndoOrigin::MultiRename),
        crate::JobRequest::Mkdir { .. } => Some(UndoOrigin::Mkdir),
        crate::JobRequest::CreateFile { .. } => Some(UndoOrigin::CreateFile),
        crate::JobRequest::Pack { .. } => Some(UndoOrigin::Pack),
        crate::JobRequest::Undo { .. } => None,
    }
}

fn slot_sequence(slot: &RecoveredUndo) -> Option<u64> {
    match slot {
        RecoveredUndo::Empty => None,
        RecoveredUndo::Ready(receipt)
        | RecoveredUndo::Spent(receipt)
        | RecoveredUndo::Consuming { receipt, .. } => Some(receipt.submission_sequence()),
        RecoveredUndo::Unavailable(descriptor) => Some(descriptor.submission_sequence()),
    }
}

fn terminal_candidate(shared: &Arc<Shared>, id: u64) -> Option<UndoCandidate> {
    let jobs = lock(&shared.jobs);
    let record = jobs.get(&id)?;
    if matches!(record.spec.request, JobRequest::Undo { .. }) {
        return None;
    }
    if !record.state.is_terminal()
        || (record.undo_facts.effects.is_empty()
            && record.undo_facts.unavailable_reasons.is_empty())
    {
        return None;
    }
    Some(UndoCandidate {
        source_job_id: JobId::new(id),
        origin: undo_origin(&record.spec.request)?,
        // Job ids are allocated monotonically at durable submission and are
        // therefore the queue's stable submission sequence.
        submission_sequence: id,
        facts: record.undo_facts.clone(),
    })
}

fn receipt_backup_ownerships(shared: &Arc<Shared>, receipt: &UndoReceipt) -> Vec<BackupOwnership> {
    let backups = lock(&shared.known_backups);
    backups
        .iter()
        .filter(|backup| {
            backup.ownership.source_job_id() == receipt.source_job_id()
                && receipt.effects().iter().any(|effect| {
                    matches!(
                        effect,
                        UndoEffect::Replaced { target, backup: effect_backup, .. }
                            if backup.ownership.destination() == target
                                && &backup.ownership == effect_backup
                    )
                })
        })
        .map(|backup| backup.ownership.clone())
        .collect()
}

fn arm_terminal_job(shared: &Arc<Shared>, id: u64) {
    let Some(candidate) = terminal_candidate(shared, id) else {
        return;
    };

    let obsolete = {
        let mut slot = lock(&shared.undo_slot);
        if slot_sequence(&slot).is_some_and(|current| current >= candidate.submission_sequence) {
            return;
        }

        let previous = match &*slot {
            RecoveredUndo::Ready(receipt) => receipt_backup_ownerships(shared, receipt),
            _ => Vec::new(),
        };
        let next = if candidate.facts.unavailable_reasons.is_empty() {
            let receipt = UndoReceipt::new(
                candidate.source_job_id,
                candidate.origin,
                candidate.submission_sequence,
                candidate.facts.effects,
            );
            if journal_write(shared, |journal| journal.record_undo_ready(&receipt)).is_err() {
                *slot = RecoveredUndo::Unavailable(UndoUnavailable::new(
                    candidate.source_job_id,
                    candidate.origin,
                    candidate.submission_sequence,
                    "the undo slot could not be made durable",
                ));
                return;
            }
            RecoveredUndo::Ready(receipt)
        } else {
            let reason = candidate
                .facts
                .unavailable_reasons
                .first()
                .cloned()
                .unwrap_or_else(|| "operation contains an irreversible change".to_owned());
            let descriptor = UndoUnavailable::new(
                candidate.source_job_id,
                candidate.origin,
                candidate.submission_sequence,
                reason,
            );
            if journal_write(shared, |journal| {
                journal.record_undo_unavailable(&descriptor)
            })
            .is_err()
            {
                *slot = RecoveredUndo::Unavailable(descriptor);
                return;
            }
            RecoveredUndo::Unavailable(descriptor)
        };
        *slot = next;
        previous
    };

    for ownership in obsolete {
        let _ = schedule_backup_cleanup_shared(shared, ownership);
    }
}

fn reverse_job_record(
    receipt: &UndoReceipt,
    items: Vec<ReversePlanItem>,
    awaiting_resume: bool,
) -> JobRecord {
    JobRecord {
        needs_scan: false,
        spec: JobSpec::new(
            JobRequest::Undo {
                source_job_id: receipt.source_job_id(),
            },
            ConflictPolicy::Fail,
        )
        .with_error_policy(helm_api::ErrorPolicy::Stop),
        items: Vec::new(),
        cursor: 0,
        state: JobState::Queued,
        control: Control::default(),
        progress: Progress {
            items_done: 0,
            items_total: items.len() as u64,
            bytes_done: 0,
            bytes_total: 0,
        },
        failures: Vec::new(),
        skipped: 0,
        parked_on: None,
        once: None,
        for_the_rest: None,
        generation: 1,
        running: false,
        awaiting_resume,
        undo_facts: JobUndoFacts::default(),
        reverse_items: Some(items),
    }
}

/// Resolve a preflight item index back to the exact public path it guarded.
fn reverse_preflight_target(
    plan: &ReversePlan,
    error: &ReversePreflightError,
) -> Option<helm_vfs::VPath> {
    let (item_index, refusal) = match error {
        ReversePreflightError::Refused { item_index, reason } => (*item_index, Some(reason)),
        ReversePreflightError::Failed { item_index, .. }
        | ReversePreflightError::TrashFailed { item_index, .. } => (*item_index, None),
    };
    let item = plan.items().get(item_index)?;
    let path = match item {
        ReversePlanItem::RemoveCreated { target, .. }
        | ReversePlanItem::RestoreReplaced { target, .. } => target.path(),
        ReversePlanItem::Relocate {
            source,
            destination,
            ..
        } => {
            if matches!(refusal, Some(ReverseRefusal::DestinationOccupied)) {
                destination.path()
            } else {
                source.path()
            }
        }
        ReversePlanItem::RestoreTrashed { original, .. } => original.path(),
    };
    Some(path.clone())
}

fn reverse_plan_matches_provider(plan: &ReversePlan, identity: &ProviderIdentity) -> bool {
    plan.items().iter().all(|item| match item {
        ReversePlanItem::RemoveCreated { target, .. } => target.provider() == identity,
        ReversePlanItem::Relocate {
            source,
            destination,
            ..
        } => source.provider() == identity && destination.provider() == identity,
        ReversePlanItem::RestoreReplaced { target, backup, .. } => {
            target.provider() == identity && backup.destination().provider() == identity
        }
        ReversePlanItem::RestoreTrashed { original, .. } => original.provider() == identity,
    })
}

fn unavailable_status(receipt: &UndoReceipt, reason: impl Into<String>) -> EngineUndoStatus {
    EngineUndoStatus::Unavailable(UndoUnavailable::new(
        receipt.source_job_id(),
        receipt.origin(),
        receipt.submission_sequence(),
        reason,
    ))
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

/// One obsolete backup whose last cleanup attempt was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupCleanupFailure {
    ownership: BackupOwnership,
    kind: BackupCleanupFailureKind,
    message: String,
}

/// Why an exact obsolete-backup cleanup was retained for a later retry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupCleanupFailureKind {
    /// The engine was opened without a stable identity for its provider.
    ProviderIdentityUnconfigured,
    /// The durable ownership names a different provider.
    ProviderIdentityMismatch,
    /// The requested path or tag conflicts with another durable ownership fact.
    OwnershipMismatch,
    /// The provider refused or failed the exact discard.
    Provider,
    /// Cleanup succeeded but its durable completion record failed.
    Journal,
}

impl BackupCleanupFailure {
    pub fn ownership(&self) -> &BackupOwnership {
        &self.ownership
    }

    pub fn kind(&self) -> BackupCleanupFailureKind {
        self.kind
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

fn remember_backup_cleanup_failure(
    shared: &Arc<Shared>,
    ownership: &BackupOwnership,
    kind: BackupCleanupFailureKind,
    message: String,
) {
    let mut failures = lock(&shared.backup_cleanup_failures);
    failures.retain(|failure| failure.ownership != *ownership);
    failures.push(BackupCleanupFailure {
        ownership: ownership.clone(),
        kind,
        message,
    });
}

fn schedule_backup_cleanup_shared(shared: &Arc<Shared>, ownership: BackupOwnership) -> Result<()> {
    journal_write(shared, |journal| {
        journal.record_backup_cleanup_pending(&ownership)
    })?;
    {
        let mut pending = lock(&shared.pending_backup_cleanups);
        if !pending.contains(&ownership) {
            pending.push(ownership.clone());
        }
    }
    attempt_pending_backup_cleanup(shared, &ownership)
}

fn retire_replacement_backup(shared: &Arc<Shared>, ownership: BackupOwnership) {
    let still_owned = lock(&shared.known_backups)
        .iter()
        .any(|pending| pending.ownership == ownership);
    if !still_owned {
        return;
    }
    if let Err(error) = schedule_backup_cleanup_shared(shared, ownership.clone()) {
        let already_visible = lock(&shared.backup_cleanup_failures)
            .iter()
            .any(|failure| failure.ownership == ownership);
        if !already_visible {
            remember_backup_cleanup_failure(
                shared,
                &ownership,
                BackupCleanupFailureKind::Journal,
                error.to_string(),
            );
        }
    }
}

fn attempt_pending_backup_cleanup(shared: &Arc<Shared>, ownership: &BackupOwnership) -> Result<()> {
    let provider_identity = match validated_provider_identity(shared) {
        Ok(identity) => identity,
        Err(issue) => {
            let err = OpsError::InvalidRequest {
                message: format!("{}; exact backup cleanup retained", issue.reason()),
            };
            remember_backup_cleanup_failure(
                shared,
                ownership,
                if issue == ProviderIdentityIssue::Unconfigured {
                    BackupCleanupFailureKind::ProviderIdentityUnconfigured
                } else {
                    BackupCleanupFailureKind::ProviderIdentityMismatch
                },
                err.to_string(),
            );
            return Err(err);
        }
    };
    if ownership.destination().provider() != provider_identity {
        let err = OpsError::InvalidRequest {
            message: format!(
                "backup cleanup provider {} does not match engine provider {}",
                ownership.destination().provider().as_str(),
                provider_identity.as_str()
            ),
        };
        remember_backup_cleanup_failure(
            shared,
            ownership,
            BackupCleanupFailureKind::ProviderIdentityMismatch,
            err.to_string(),
        );
        return Err(err);
    }
    let recorded_mismatch = lock(&shared.known_backups)
        .iter()
        .find(|backup| {
            backup.ownership.source_job_id() == ownership.source_job_id()
                && backup.ownership.item_index() == ownership.item_index()
        })
        .is_some_and(|backup| backup.ownership != *ownership);
    if recorded_mismatch {
        let err = OpsError::InvalidRequest {
            message: format!(
                "backup cleanup path or tag does not match the owned backup for job {} item {}",
                ownership.source_job_id().get(),
                ownership.item_index()
            ),
        };
        remember_backup_cleanup_failure(
            shared,
            ownership,
            BackupCleanupFailureKind::OwnershipMismatch,
            err.to_string(),
        );
        return Err(err);
    }
    if let Err(err) = shared
        .provider
        .discard_undo_backup(ownership.destination().path(), ownership.tag())
    {
        remember_backup_cleanup_failure(
            shared,
            ownership,
            BackupCleanupFailureKind::Provider,
            err.to_string(),
        );
        return Err(err.into());
    }
    if let Err(err) = journal_write(shared, |journal| {
        journal.record_backup_cleanup_complete(ownership)
    }) {
        remember_backup_cleanup_failure(
            shared,
            ownership,
            BackupCleanupFailureKind::Journal,
            err.to_string(),
        );
        return Err(err);
    }
    lock(&shared.pending_backup_cleanups).retain(|pending| pending != ownership);
    lock(&shared.backup_cleanup_failures).retain(|failure| failure.ownership != *ownership);
    lock(&shared.known_backups).retain(|backup| backup.ownership != *ownership);
    Ok(())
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
    ///
    /// Trash items use [`OsTrash`] by default; tests substitute with
    /// [`Self::with_trash`].
    pub fn new(
        provider: Arc<dyn VfsProvider + Send + Sync>,
        sink: impl Fn(JobEvent) + Send + Sync + 'static,
    ) -> Self {
        let require_live_provider_identity = provider.stable_undo_identity().is_some();
        Self {
            shared: Arc::new(Shared {
                provider,
                provider_identity: None,
                require_live_provider_identity,
                trash: Arc::new(OsTrash::new()),
                jobs: Mutex::new(BTreeMap::new()),
                changed: Condvar::new(),
                next_id: AtomicU64::new(1),
                sink: Box::new(sink),
                max_concurrent: 1,
                journal: Mutex::new(None),
                pending_backup_cleanups: Mutex::new(Vec::new()),
                backup_cleanup_failures: Mutex::new(Vec::new()),
                known_backups: Mutex::new(Vec::new()),
                undo_slot: Mutex::new(RecoveredUndo::Empty),
                submission_lock: Mutex::new(()),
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
        journal: Journal,
        sink: impl Fn(JobEvent) + Send + Sync + 'static,
    ) -> Result<Self> {
        Self::open_with_optional_provider_identity(provider, None, journal, sink)
    }

    /// Open a durable engine with the provider identity needed for exact cleanup recovery.
    pub fn open_with_provider_identity(
        provider: Arc<dyn VfsProvider + Send + Sync>,
        provider_identity: ProviderIdentity,
        journal: Journal,
        sink: impl Fn(JobEvent) + Send + Sync + 'static,
    ) -> Result<Self> {
        Self::open_with_optional_provider_identity(provider, Some(provider_identity), journal, sink)
    }

    fn open_with_optional_provider_identity(
        provider: Arc<dyn VfsProvider + Send + Sync>,
        provider_identity: Option<ProviderIdentity>,
        mut journal: Journal,
        sink: impl Fn(JobEvent) + Send + Sync + 'static,
    ) -> Result<Self> {
        let require_live_provider_identity = provider.stable_undo_identity().is_some();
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
                provider_identity,
                require_live_provider_identity,
                trash: Arc::new(OsTrash::new()),
                jobs: Mutex::new(jobs),
                changed: Condvar::new(),
                next_id: AtomicU64::new(recovered.last_id + 1),
                sink: Box::new(sink),
                max_concurrent: 1,
                journal: Mutex::new(Some(journal)),
                pending_backup_cleanups: Mutex::new(recovered.pending_backup_cleanups),
                backup_cleanup_failures: Mutex::new(Vec::new()),
                known_backups: Mutex::new(recovered.pending_backups),
                undo_slot: Mutex::new(recovered.undo),
                submission_lock: Mutex::new(()),
            }),
        };
        engine.recover_consuming_undo()?;
        engine.retry_pending_backup_cleanups_once();
        engine.retire_checkpointed_replacement_backups();
        Ok(engine)
    }

    /// Start whatever recovery put back in the queue.
    ///
    /// Separate from [`Self::open`] so a caller can inspect the recovered
    /// queue — or decide not to resume it at all — before work begins. A
    /// restart that started copying before anyone could look would be a
    /// surprising thing for a file manager to do.
    pub fn resume_recovered(&self) {
        {
            let mut jobs = lock(&self.shared.jobs);
            for record in jobs.values_mut() {
                record.awaiting_resume = false;
            }
        }
        self.start_ready();
    }

    fn retire_checkpointed_replacement_backups(&self) {
        let completed: Vec<BackupOwnership> = lock(&self.shared.jobs)
            .values()
            .filter_map(|record| {
                record
                    .reverse_items
                    .as_ref()
                    .map(|items| (items, record.cursor))
            })
            .flat_map(|(items, cursor)| items.iter().take(cursor))
            .filter_map(|item| match item {
                ReversePlanItem::RestoreReplaced { backup, .. } => Some(backup.clone()),
                _ => None,
            })
            .collect();
        for ownership in completed {
            retire_replacement_backup(&self.shared, ownership);
        }
    }

    /// Start one recovered job that reopened as [`JobState::Queued`].
    ///
    /// The per-job form of [`Self::resume_recovered`]: validates that `id`
    /// names a queued recovered job, arms it (clears [`JobSummary::awaiting_resume`]),
    /// then starts **that** job when a concurrency slot is free. Other
    /// recovered siblings stay idle until they are armed too — unlike
    /// [`Self::resume_recovered`], which arms every recovered job then hands
    /// startable work to [`Self::start_ready`]. Refuses unknown ids and
    /// non-queued states — a paused live job still goes through
    /// [`Self::resume`], not this.
    ///
    /// # Errors
    ///
    /// [`OpsError::InvalidRequest`] if the job does not exist or is not
    /// queued.
    pub fn resume_recovered_job(&self, id: JobId) -> Result<()> {
        {
            let mut jobs = lock(&self.shared.jobs);
            let record = jobs
                .get_mut(&id.get())
                .ok_or_else(|| Self::unknown_job(id))?;
            if record.state != JobState::Queued {
                return Err(OpsError::InvalidRequest {
                    message: format!("{id} is {:?}, not a recovered queued job", record.state),
                });
            }
            record.awaiting_resume = false;
        }
        self.start_job(id.get());
        Ok(())
    }

    /// How many jobs may run at once. Default 1 — see the module docs.
    pub fn with_max_concurrent(mut self, max: usize) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.max_concurrent = max.max(1);
        }
        self
    }

    /// Replace the trash port (default [`OsTrash`]). Tests inject
    /// [`helm_platform::trash::FakeTrash`].
    pub fn with_trash(mut self, trash: Arc<dyn Trash>) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.trash = trash;
        }
        self
    }

    /// Set the stable identity persisted beside provider-bound undo facts before live work.
    ///
    /// This builder does not retry cleanup recovered during [`Self::open`]. Use
    /// [`Self::open_with_provider_identity`] when startup cleanup is required.
    pub fn with_provider_identity(mut self, identity: ProviderIdentity) -> Self {
        if let Some(shared) = Arc::get_mut(&mut self.shared) {
            shared.provider_identity = Some(identity);
        }
        self
    }

    fn recover_consuming_undo(&self) -> Result<()> {
        let consuming = match &*lock(&self.shared.undo_slot) {
            RecoveredUndo::Consuming {
                receipt,
                reverse_job,
            } => Some((receipt.clone(), *reverse_job)),
            _ => None,
        };
        let Some((receipt, reverse_job)) = consuming else {
            return Ok(());
        };

        let exists = lock(&self.shared.jobs).contains_key(&reverse_job.get());
        if !exists {
            let plan = plan_reversal(&receipt).map_err(|error| OpsError::Journal {
                message: format!("cannot reconstruct prepared undo job: {error}"),
            })?;
            journal_write(&self.shared, |journal| {
                journal.submitted_reverse(reverse_job, receipt.source_job_id(), plan.items())
            })?;
            lock(&self.shared.jobs).insert(
                reverse_job.get(),
                reverse_job_record(&receipt, plan.items().to_vec(), true),
            );
        }
        journal_write(&self.shared, |journal| journal.record_undo_spent(&receipt))?;
        *lock(&self.shared.undo_slot) = RecoveredUndo::Spent(receipt);
        Ok(())
    }

    /// The VFS provider this engine routes jobs through.
    ///
    /// Frontends that attach an engine to a [`helm_core::Workspace`] must
    /// pass that workspace's shared provider so dynamic mounts (archives)
    /// stay visible to both sides.
    pub fn provider(&self) -> &Arc<dyn VfsProvider + Send + Sync> {
        &self.shared.provider
    }

    /// Actual semantic effects captured from completed items of `job`.
    pub fn undo_facts(&self, job: JobId) -> Option<JobUndoFacts> {
        lock(&self.shared.jobs)
            .get(&job.get())
            .map(|record| record.undo_facts.clone())
    }

    /// Bounded global undo state. Any unfinished mutating job masks the slot as busy.
    pub fn undo_status(&self) -> EngineUndoStatus {
        if lock(&self.shared.jobs)
            .values()
            .any(|record| record.running || !record.state.is_terminal())
        {
            return EngineUndoStatus::Busy;
        }
        let slot = lock(&self.shared.undo_slot).clone();
        match slot {
            RecoveredUndo::Empty | RecoveredUndo::Spent(_) => EngineUndoStatus::Empty,
            RecoveredUndo::Consuming { .. } => EngineUndoStatus::Busy,
            RecoveredUndo::Ready(receipt) => {
                if lock(&self.shared.journal).is_none() {
                    return unavailable_status(&receipt, "Undo requires a durable queue");
                }
                let provider_identity = match validated_provider_identity(&self.shared) {
                    Ok(identity) => identity,
                    Err(issue) => return unavailable_status(&receipt, issue.reason()),
                };
                let plan = match plan_reversal(&receipt) {
                    Ok(plan) => plan,
                    Err(error) => {
                        return unavailable_status(
                            &receipt,
                            format!("Undo plan is not supported: {error}"),
                        )
                    }
                };
                if !reverse_plan_matches_provider(&plan, provider_identity) {
                    return unavailable_status(
                        &receipt,
                        "Undo record belongs to a different storage provider",
                    );
                }
                EngineUndoStatus::Ready(EngineUndoDescriptor {
                    source_job_id: receipt.source_job_id(),
                    origin: receipt.origin(),
                    submission_sequence: receipt.submission_sequence(),
                })
            }
            RecoveredUndo::Unavailable(descriptor) => EngineUndoStatus::Unavailable(descriptor),
        }
    }

    /// Consume the ready slot and submit its complete inverse as one durable queue job.
    pub fn submit_undo(&self) -> Result<JobId> {
        let _submission = lock(&self.shared.submission_lock);
        if lock(&self.shared.jobs)
            .values()
            .any(|record| record.running || !record.state.is_terminal())
        {
            return Err(crate::UndoSubmitError::Busy.into());
        }
        if lock(&self.shared.journal).is_none() {
            return Err(crate::UndoSubmitError::PersistenceUnavailable.into());
        }
        let provider_identity = validated_provider_identity(&self.shared).map_err(|issue| {
            if issue == ProviderIdentityIssue::Unconfigured {
                crate::UndoSubmitError::ProviderIdentityUnavailable
            } else {
                crate::UndoSubmitError::Unavailable {
                    reason: issue.reason().to_owned(),
                }
            }
        })?;

        let mut slot = lock(&self.shared.undo_slot);
        let receipt = match &*slot {
            RecoveredUndo::Empty => return Err(crate::UndoSubmitError::Empty.into()),
            RecoveredUndo::Ready(receipt) => receipt.clone(),
            RecoveredUndo::Unavailable(descriptor) => {
                return Err(crate::UndoSubmitError::Unavailable {
                    reason: descriptor.reason().to_owned(),
                }
                .into());
            }
            RecoveredUndo::Consuming { .. } => {
                return Err(crate::UndoSubmitError::Consuming.into());
            }
            RecoveredUndo::Spent(_) => return Err(crate::UndoSubmitError::Spent.into()),
        };

        let plan = plan_reversal(&receipt).map_err(crate::UndoSubmitError::from)?;
        if !reverse_plan_matches_provider(&plan, provider_identity) {
            return Err(crate::UndoSubmitError::Unavailable {
                reason: "Undo record belongs to a different storage provider".to_owned(),
            }
            .into());
        }
        if let Err(source) = preflight_reverse_plan_with_trash(
            &plan,
            provider_identity,
            &*self.shared.provider,
            &*self.shared.trash,
        ) {
            return Err(crate::UndoSubmitError::Preflight {
                target: reverse_preflight_target(&plan, &source),
                source,
            }
            .into());
        }

        let id = JobId::new(self.shared.next_id.fetch_add(1, Ordering::Relaxed));
        journal_write(&self.shared, |journal| {
            journal.record_undo_spend_prepared(&receipt, id)
        })?;
        *slot = RecoveredUndo::Consuming {
            receipt: receipt.clone(),
            reverse_job: id,
        };

        journal_write(&self.shared, |journal| {
            journal.submitted_reverse(id, receipt.source_job_id(), plan.items())
        })?;

        let record = reverse_job_record(&receipt, plan.items().to_vec(), false);
        lock(&self.shared.jobs).insert(id.get(), record);

        if journal_write(&self.shared, |journal| journal.record_undo_spent(&receipt)).is_ok() {
            *slot = RecoveredUndo::Spent(receipt);
        }
        drop(slot);

        self.emit(JobEvent {
            job: id,
            generation: 1,
        });
        self.start_ready();
        Ok(id)
    }

    /// Journal and perform cleanup of one exact obsolete overwrite backup.
    pub fn schedule_backup_cleanup(&self, ownership: BackupOwnership) -> Result<()> {
        schedule_backup_cleanup_shared(&self.shared, ownership)
    }

    /// Exact cleanup records that remain durable after a refusal or crash.
    pub fn pending_backup_cleanups(&self) -> Vec<BackupOwnership> {
        lock(&self.shared.pending_backup_cleanups).clone()
    }

    /// Last refusal for each exact cleanup that remains pending.
    pub fn backup_cleanup_failures(&self) -> Vec<BackupCleanupFailure> {
        lock(&self.shared.backup_cleanup_failures).clone()
    }

    fn retry_pending_backup_cleanups_once(&self) {
        for ownership in self.pending_backup_cleanups() {
            let _ = attempt_pending_backup_cleanup(&self.shared, &ownership);
        }
    }

    /// Scan `spec` and queue it. Returns as soon as the job is accepted; the
    /// work happens on a worker thread.
    ///
    /// # Errors
    ///
    /// [`OpsError::InvalidRequest`] if the request cannot mean anything. The
    /// job is not queued and nothing was touched.
    pub fn submit(&self, spec: JobSpec) -> Result<JobId> {
        self.submit_inner(spec, false)
    }

    /// Accept explicit copy/move intent without probing storage. Planning uses
    /// the same bounded worker admission as execution; failures become job state.
    pub fn submit_deferred(&self, spec: JobSpec) -> Result<JobId> {
        if !matches!(&spec.request, JobRequest::Copy { sources, .. } | JobRequest::Move { sources, .. } if !sources.is_empty())
        {
            return Err(OpsError::InvalidRequest {
                message: "deferred submission requires a nonempty copy or move".into(),
            });
        }
        self.submit_inner(spec, true)
    }

    fn submit_inner(&self, spec: JobSpec, needs_scan: bool) -> Result<JobId> {
        let _submission = lock(&self.shared.submission_lock);
        let plan = if needs_scan {
            crate::Plan::default()
        } else {
            crate::plan::scan(&*self.shared.provider, &spec)?
        };
        let id = self.shared.next_id.fetch_add(1, Ordering::Relaxed);

        let record = JobRecord {
            needs_scan,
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
            awaiting_resume: false,
            undo_facts: JobUndoFacts::default(),
            reverse_items: None,
        };

        journal_write(&self.shared, |journal| {
            if needs_scan {
                return journal.submitted_deferred(JobId::new(id), &record.spec, None);
            }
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
    ///
    /// A running job is stopped by its own worker, which settles it through
    /// [`finish`] — journal included. A job with no worker to notice is
    /// settled here instead, and that half used to write nothing durable: the
    /// state changed in memory and the reopened queue saw the job back at
    /// `Queued`, so a frontend that had reported `Cancelled` had told the user
    /// something the next process disagreed with (FINDING-6). `Cancelled` is
    /// terminal, and a terminal state that only ever existed in memory is not
    /// one.
    pub fn cancel(&self, id: JobId) -> Result<()> {
        self.with_control(id, Control::cancel)?;
        // A job that never started has no worker to notice, so settle it here.
        let settle_here = {
            let jobs = lock(&self.shared.jobs);
            let record = jobs.get(&id.get()).ok_or_else(|| Self::unknown_job(id))?;
            !record.running && !record.state.is_terminal()
        };
        if !settle_here {
            return Ok(());
        }

        // Durable before observable, the order and the reason `finish` has:
        // the other order leaves a window in which a caller has been told the
        // job is cancelled and the journal does not yet know. Writing it
        // outside the jobs lock keeps a journal fsync off the path every query
        // waits on.
        let _ = journal_write(&self.shared, |journal| {
            journal.terminal(id, JobState::Cancelled)
        });

        let event = {
            let mut jobs = lock(&self.shared.jobs);
            // Re-checked, because a worker may have claimed the job between
            // the two locks. If one did, its own `finish` settles it — and the
            // control flag set above is what that worker reads first, so the
            // outcome is `Cancelled` either way and the record just written
            // stays true. A duplicate `Terminal` record replays to the same
            // state, so the overlap costs a line rather than correctness.
            let settled = jobs.get_mut(&id.get()).is_some_and(|record| {
                if record.running || record.state.is_terminal() {
                    false
                } else {
                    record.state = JobState::Cancelled;
                    // Keep the job busy until its terminal facts have armed
                    // the slot; no query may observe the older slot between
                    // these two durable transitions.
                    record.running = true;
                    true
                }
            });
            if settled {
                self.shared.touch(&mut jobs, id.get())
            } else {
                None
            }
        };
        if let Some(event) = event {
            arm_terminal_job(&self.shared, id.get());
            if let Some(record) = lock(&self.shared.jobs).get_mut(&id.get()) {
                record.running = false;
            }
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

    /// First nonterminal job referencing this mount, including reverse plans.
    /// Inspection stays beside queue-owned paths; no plans cross the API boundary.
    pub fn job_using_path(&self, root: &helm_vfs::VPath) -> Option<JobId> {
        use crate::{JobRequest, ReversePlanItem};
        let uses = |path: &helm_vfs::VPath| path.segments().starts_with(root.segments());
        // Sources can be directory ancestors of the mount. Moves keep a
        // shallow plan until their worker expands a merge/CrossDevice fallback.
        let overlaps =
            |path: &helm_vfs::VPath| uses(path) || root.segments().starts_with(path.segments());
        let jobs = lock(&self.shared.jobs);
        jobs.iter().find_map(|(id, record)| {
            if record.state.is_terminal() && !record.running {
                return None;
            }
            let request_uses = match &record.spec.request {
                JobRequest::Copy {
                    sources,
                    destination,
                }
                | JobRequest::Move {
                    sources,
                    destination,
                }
                | JobRequest::Pack {
                    sources,
                    destination,
                } => uses(destination) || sources.iter().any(overlaps),
                JobRequest::Delete { targets, recursive } => targets
                    .iter()
                    .any(|path| uses(path) || (*recursive && overlaps(path))),
                JobRequest::Trash { targets } => targets.iter().any(overlaps),
                JobRequest::Rename { from, to } => overlaps(from) || overlaps(to),
                JobRequest::MultiRename { pairs } => {
                    pairs.iter().any(|(a, b)| overlaps(a) || overlaps(b))
                }
                JobRequest::Mkdir { path } | JobRequest::CreateFile { path } => uses(path),
                JobRequest::Undo { .. } => record.reverse_items.as_ref().is_none_or(|items| {
                    items.iter().any(|item| match item {
                        ReversePlanItem::RemoveCreated { target, .. } => overlaps(target.path()),
                        ReversePlanItem::Relocate {
                            source,
                            destination,
                            ..
                        } => overlaps(source.path()) || overlaps(destination.path()),
                        ReversePlanItem::RestoreReplaced { target, backup, .. } => {
                            overlaps(target.path()) || overlaps(backup.destination().path())
                        }
                        ReversePlanItem::RestoreTrashed { original, .. } => {
                            overlaps(original.path())
                        }
                    })
                }),
            };
            (request_uses
                || record.items.iter().any(|item| {
                    if item.action() == crate::ItemAction::MoveEntry {
                        overlaps(item.target()) || item.source().is_some_and(overlaps)
                    } else {
                        uses(item.target()) || item.source().is_some_and(uses)
                    }
                }))
            .then_some(JobId::new(*id))
        })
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
            let record = jobs.get(&id.get())?;
            let state = record.state;
            if (state.is_terminal() && !record.running)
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
                    .find(|(_, record)| startable(record))
                    .map(|(id, _)| *id)
            };
            let Some(id) = next else { return };

            {
                let mut jobs = lock(&self.shared.jobs);
                if jobs.values().filter(|record| record.running).count()
                    >= self.shared.max_concurrent
                {
                    return;
                }
                match jobs.get_mut(&id) {
                    Some(record) if startable(record) => {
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

    /// Start the worker for one specific job when it is startable and under
    /// the concurrency cap. Never selects a different queued sibling.
    fn start_job(&self, id: u64) {
        {
            let jobs = lock(&self.shared.jobs);
            let running = jobs.values().filter(|record| record.running).count();
            if running >= self.shared.max_concurrent {
                return;
            }
            match jobs.get(&id) {
                Some(record) if startable(record) => {}
                _ => return,
            }
        }

        {
            let mut jobs = lock(&self.shared.jobs);
            let running = jobs.values().filter(|record| record.running).count();
            if running >= self.shared.max_concurrent {
                return;
            }
            match jobs.get_mut(&id) {
                Some(record) if startable(record) => {
                    record.running = true;
                    record.state = JobState::Running;
                }
                // Somebody else claimed it between the two locks.
                _ => return,
            }
        }

        let shared = Arc::clone(&self.shared);
        thread::spawn(move || run_job(shared, id));
    }
}

impl Drop for Engine {
    /// Ask every job to stop, **without deciding anything about it**.
    ///
    /// Workers hold their own `Arc<Shared>`, so they finish the item they are
    /// on and exit rather than being killed mid-write — which is what keeps a
    /// dropped engine from leaving a staging artefact behind. Interrupting them
    /// is what makes that "the item they are on" rather than "the whole plan".
    ///
    /// It *cancelled* until FINDING-8, and that was wrong in a way that cost
    /// work. A process ending and a user cancelling are different facts:
    /// `Cancelled` is terminal and durable by design (FINDING-6), so a shutdown
    /// that spelled itself that way journalled a decision nobody made. The job
    /// then came back terminal, `queue recover` would never mention it, nothing
    /// could resume it — and `helm-cli copy --queue DIR` without `--wait`, the
    /// fire-and-forget half of the CLI's own spec, therefore returned exit 0 and
    /// a job id for work that had been destroyed on the way out. Abandoning
    /// writes nothing, so the next open finds an unfinished job and puts it back
    /// as `Queued`, which is exactly what recovery is for.
    fn drop(&mut self) {
        for record in lock(&self.shared.jobs).values() {
            record.control.abandon();
        }
    }
}

/// Run storage planning outside queue, submission and workspace locks. A
/// cancelled/abandoned request can never reach its first mutation after scan.
fn prepare_deferred_plan(shared: &Arc<Shared>, id: u64) -> bool {
    let pending = {
        let jobs = lock(&shared.jobs);
        let Some(record) = jobs.get(&id) else {
            return false;
        };
        if !record.needs_scan {
            return true;
        }
        if record.control.state() == ControlState::Run {
            Some(record.spec.clone())
        } else {
            None
        }
    };
    let Some(spec) = pending else {
        finish(shared, id);
        return false;
    };
    let scanned = crate::plan::scan(&*shared.provider, &spec);
    // Cancellation wins over a scan error and cannot be lost while storage
    // was blocked. Paused/abandoned jobs retain pending intent for resumption.
    let running = lock(&shared.jobs)
        .get(&id)
        .is_some_and(|record| record.control.state() == ControlState::Run);
    if !running {
        finish(shared, id);
        return false;
    }
    let plan = match scanned {
        Ok(plan) => plan,
        Err(error) => {
            let _ = journal_write(shared, |journal| {
                journal.terminal(JobId::new(id), JobState::Failed)
            });
            fail_job(shared, id, &error);
            return false;
        }
    };
    if let Err(error) = journal_write(shared, |journal| {
        journal.submitted_deferred(JobId::new(id), &spec, Some(plan.items()))
    }) {
        fail_job(shared, id, &error);
        return false;
    }
    let event = {
        let mut jobs = lock(&shared.jobs);
        let Some(record) = jobs.get_mut(&id) else {
            return false;
        };
        record.items = plan.items().to_vec();
        record.progress.items_total = plan.item_count();
        record.progress.bytes_total = plan.total_bytes();
        record.failures = plan
            .scan_errors()
            .iter()
            .map(|error| ItemFailure {
                path: error.path.display(),
                error: error.error.clone(),
            })
            .collect();
        record.needs_scan = false;
        shared.touch(&mut jobs, id)
    };
    if let Some(event) = event {
        (shared.sink)(event);
    }
    true
}

/// One job's worker.
fn run_job(shared: Arc<Shared>, id: u64) {
    if !prepare_deferred_plan(&shared, id) {
        return;
    }

    if lock(&shared.jobs)
        .get(&id)
        .is_some_and(|record| record.reverse_items.is_some())
    {
        run_reverse_job(shared, id);
        return;
    }
    // Stable for this worker. A dynamic mount-map change after this check is
    // still caught when the receipt is armed/queried; re-hashing the whole
    // provider identity for every copied item would turn a large copy into
    // avoidable per-item mount work.
    let durable_undo_provider =
        lock(&shared.journal).is_some() && validated_provider_identity(&shared).is_ok();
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
                ControlState::Run => {
                    let cursor = record.cursor;
                    let end = pack_batch_end(&record.items, cursor);
                    if cursor >= record.items.len() {
                        None
                    } else {
                        let batch = record.items[cursor..end].to_vec();
                        Some((batch, effective_policy(record), cursor))
                    }
                }
                _ => None,
            }
        };

        let Some((batch, policy, cursor)) = taken else {
            finish(&shared, id);
            return;
        };
        let item = batch[0].clone();

        // A guarded item — the removal half of a cross-device move — runs only
        // if the copy phase was clean. Checked here rather than in the runner
        // because only the queue knows what the job has done so far.
        let guard_blocked = {
            let jobs = lock(&shared.jobs);
            jobs.get(&id).is_some_and(|record| {
                item.is_guarded() && !(record.failures.is_empty() && record.skipped == 0)
            })
        };

        // Bytes the within-item sink already reported (absolute, last sink
        // argument). Pack announces per member; copy announces per
        // `PROGRESS_STEP`. Done tops up with `bytes - announced` either way.
        let mut announced_bytes = 0u64;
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
            let backup_ownership = if let (true, Ok(provider_identity)) = (
                lock(&shared.journal).is_some(),
                validated_provider_identity(&shared).cloned(),
            ) {
                let backup_tag = match UndoBackupTag::new(format!("j{id}-i{cursor}")) {
                    Ok(tag) => tag,
                    Err(err) => {
                        fail_job(&shared, id, &OpsError::Vfs(err));
                        return;
                    }
                };
                Some(BackupOwnership::new(
                    JobId::new(id),
                    cursor,
                    EffectPath::new(provider_identity, item.target().clone()),
                    backup_tag,
                ))
            } else {
                None
            };
            let checkpoint = |state: BackupCheckpoint,
                              ownership: &BackupOwnership|
             -> std::result::Result<(), VfsError> {
                let recorded = journal_write(&shared, |journal| match state {
                    BackupCheckpoint::Owned => journal.record_backup_owned(ownership),
                    BackupCheckpoint::Stashed => journal.record_backup_stashed(ownership),
                    BackupCheckpoint::Published => journal.record_backup_published(ownership),
                });
                if recorded.is_ok() {
                    remember_backup_checkpoint(&shared, state, ownership);
                }
                recorded.map_err(|err| VfsError::Other {
                    message: err.to_string(),
                })
            };
            let overwrite_backup = backup_ownership.map(|ownership| OverwriteBackupContext {
                ownership,
                checkpoint: &checkpoint,
            });
            let require_copy_proof = item.action() == crate::ItemAction::CopyFile
                && item.bytes() <= UNDO_PROOF_STREAM_LIMIT_BYTES
                && durable_undo_provider
                && shared
                    .provider
                    .capabilities_at(item.target())
                    .is_ok_and(|capabilities| capabilities.strong_mutation_proof);
            let ctx = ItemContext {
                provider: &*shared.provider,
                policy,
                control,
                progress: Some(&sink),
                staging_tag: tag,
                on_copy_path: None,
                force_generic_copy: false,
                require_copy_proof,
                trash: &*shared.trash,
                overwrite_backup,
            };
            let outcome = if item.action() == crate::ItemAction::PackMember {
                execute_pack_members(&batch, &ctx)
            } else {
                execute(&item, &ctx)
            };
            announced_bytes = *lock(&announced);
            outcome
        };

        let batch_len = if item.action() == crate::ItemAction::PackMember {
            batch.len()
        } else {
            1
        };

        // Fold the outcome back into the record. This is the checkpoint: the
        // item boundary, which is where the provider's atomic publish already
        // makes "done" a durable fact (ADR-0012).
        let mut checkpoints: Vec<(usize, ItemOutcome, u64, JobUndoFacts)> = Vec::new();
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
                Executed::Done { bytes, mutations } => {
                    let facts =
                        bind_item_mutations(validated_provider_identity(&shared), mutations);
                    record.undo_facts.effects.extend(facts.effects.clone());
                    record
                        .undo_facts
                        .unavailable_reasons
                        .extend(facts.unavailable_reasons.clone());
                    checkpoints.push((cursor, ItemOutcome::Done, bytes, facts));
                    for offset in 1..batch_len {
                        checkpoints.push((
                            cursor + offset,
                            ItemOutcome::Done,
                            0,
                            JobUndoFacts::default(),
                        ));
                    }
                    record.cursor = record.cursor.saturating_add(batch_len);
                    record.progress.items_done =
                        record.progress.items_done.saturating_add(batch_len as u64);
                    // The within-item sink already counted what it announced.
                    // Top up only the unannounced remainder — works for copy
                    // (`PROGRESS_STEP` cadence) and pack (per-member cadence).
                    record.progress.bytes_done = record
                        .progress
                        .bytes_done
                        .saturating_add(bytes.saturating_sub(announced_bytes));
                }
                Executed::Skipped => {
                    for offset in 0..batch_len {
                        checkpoints.push((
                            cursor + offset,
                            ItemOutcome::Skipped,
                            0,
                            JobUndoFacts::default(),
                        ));
                    }
                    record.cursor = record.cursor.saturating_add(batch_len);
                    record.skipped = record.skipped.saturating_add(batch_len as u64);
                    record.progress.items_done =
                        record.progress.items_done.saturating_add(batch_len as u64);
                }
                Executed::Failed(error) => {
                    checkpoints.push((cursor, ItemOutcome::Failed, 0, JobUndoFacts::default()));
                    for offset in 1..batch_len {
                        checkpoints.push((
                            cursor + offset,
                            ItemOutcome::Skipped,
                            0,
                            JobUndoFacts::default(),
                        ));
                    }
                    record.cursor = record.cursor.saturating_add(batch_len);
                    record.progress.items_done =
                        record.progress.items_done.saturating_add(batch_len as u64);
                    record.failures.push(ItemFailure {
                        path: item.target().display(),
                        error,
                    });
                    if record.spec.error_policy == helm_api::ErrorPolicy::Stop {
                        record.state = JobState::Failed;
                        stop = true;
                    }
                }
                Executed::FailedWithMutations { error, mutations } => {
                    let facts =
                        bind_item_mutations(validated_provider_identity(&shared), mutations);
                    record.undo_facts.effects.extend(facts.effects.clone());
                    record
                        .undo_facts
                        .unavailable_reasons
                        .extend(facts.unavailable_reasons.clone());
                    checkpoints.push((cursor, ItemOutcome::Failed, 0, facts));
                    for offset in 1..batch_len {
                        checkpoints.push((
                            cursor + offset,
                            ItemOutcome::Skipped,
                            0,
                            JobUndoFacts::default(),
                        ));
                    }
                    record.cursor = record.cursor.saturating_add(batch_len);
                    record.progress.items_done =
                        record.progress.items_done.saturating_add(batch_len as u64);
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
                    // `running` clears in the same lock as the park: `wait`
                    // returns on `AwaitingDecision` without looking at the
                    // flag, and a caller that then `resolve_conflict`s races
                    // `start_ready` against the later `mark_stopped`. When
                    // that loses, the job sits at `Queued` with nobody to
                    // honour a pause that was set while parked (CI flake on
                    // `a_paused_job_that_is_unparked_is_still_started_…`).
                    record.running = false;
                    record.state = JobState::AwaitingDecision;
                    record.parked_on = Some(crate::ParkedConflict {
                        source: item.source().map(|path| path.display()),
                        target: item.target().display(),
                        collision,
                    });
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
                // checkpoint means. For a pack batch that means the whole
                // archive encode runs again — never a half-published dest.
                Executed::Interrupted => {}
            }
            let event = shared.touch(&mut jobs, id);
            (event, stop)
        };

        for (index, outcome, bytes, facts) in checkpoints {
            if let Err(err) = journal_write(&shared, |journal| {
                journal.finished(
                    JobId::new(id),
                    index,
                    outcome,
                    bytes,
                    &facts.effects,
                    &facts.unavailable_reasons,
                )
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

        if stop {
            mark_stopped(&shared, id);
        }
        if let Some(event) = event {
            (shared.sink)(event);
        }
        shared.changed.notify_all();
        if stop {
            return;
        }
    }
}

fn reverse_item_path(item: &ReversePlanItem) -> String {
    match item {
        ReversePlanItem::RemoveCreated { target, .. }
        | ReversePlanItem::RestoreReplaced { target, .. } => target.path().display(),
        ReversePlanItem::Relocate { source, .. } => source.path().display(),
        ReversePlanItem::RestoreTrashed { original, .. } => original.path().display(),
    }
}

fn reverse_failure(outcome: ReverseItemOutcome) -> Option<VfsError> {
    match outcome {
        ReverseItemOutcome::Removed
        | ReverseItemOutcome::Relocated
        | ReverseItemOutcome::ReplacementRestored
        | ReverseItemOutcome::TrashRestored
        | ReverseItemOutcome::AlreadyRemoved
        | ReverseItemOutcome::AlreadyRelocated
        | ReverseItemOutcome::AlreadyRestored
        | ReverseItemOutcome::AlreadyTrashRestored => None,
        ReverseItemOutcome::Refused(reason) => Some(VfsError::Other {
            message: format!("undo refused: {reason:?}"),
        }),
        ReverseItemOutcome::Failed(error) => Some(error),
        ReverseItemOutcome::TrashFailed(error) => Some(VfsError::Other {
            message: error.to_string(),
        }),
    }
}

/// Execute a reverse plan through the same state, checkpoint and event surface as any job.
fn run_reverse_job(shared: Arc<Shared>, id: u64) {
    loop {
        let item = {
            let jobs = lock(&shared.jobs);
            let Some(record) = jobs.get(&id) else {
                return;
            };
            if record.control.state() != ControlState::Run {
                None
            } else {
                record
                    .reverse_items
                    .as_ref()
                    .and_then(|items| items.get(record.cursor))
                    .cloned()
            }
        };
        let Some(item) = item else {
            finish(&shared, id);
            return;
        };

        let outcome = match validated_provider_identity(&shared) {
            Ok(provider_identity) => execute_reverse_item_with_trash(
                &item,
                provider_identity,
                &*shared.provider,
                &*shared.trash,
                ReverseExecutionMode::Fresh,
            ),
            Err(_) => ReverseItemOutcome::Refused(crate::ReverseRefusal::ProviderIdentityMismatch),
        };
        let restored_backup = if matches!(
            outcome,
            ReverseItemOutcome::ReplacementRestored | ReverseItemOutcome::AlreadyRestored
        ) {
            match &item {
                ReversePlanItem::RestoreReplaced { backup, .. } => Some(backup.clone()),
                _ => None,
            }
        } else {
            None
        };
        let failure = reverse_failure(outcome);
        let path = reverse_item_path(&item);
        let (event, stop) = {
            let mut jobs = lock(&shared.jobs);
            let Some(record) = jobs.get_mut(&id) else {
                return;
            };
            record.cursor = record.cursor.saturating_add(1);
            record.progress.items_done = record.progress.items_done.saturating_add(1);
            let stop = if let Some(error) = failure.clone() {
                record.failures.push(ItemFailure { path, error });
                if record.spec.error_policy == helm_api::ErrorPolicy::Stop {
                    record.state = JobState::Failed;
                    true
                } else {
                    false
                }
            } else {
                false
            };
            (shared.touch(&mut jobs, id), stop)
        };

        if let Err(error) = journal_write(&shared, |journal| {
            journal.finished_reverse(
                JobId::new(id),
                lock(&shared.jobs)
                    .get(&id)
                    .map_or(0, |record| record.cursor.saturating_sub(1)),
                failure.is_none(),
            )
        }) {
            fail_job(&shared, id, &error);
            return;
        }
        if let Some(ownership) = restored_backup {
            retire_replacement_backup(&shared, ownership);
        }
        if stop {
            mark_stopped(&shared, id);
        }
        if let Some(event) = event {
            (shared.sink)(event);
        }
        shared.changed.notify_all();
        if stop {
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
            // Not terminal, so nothing is journalled below and the next open
            // recovers it as `Queued` — which is also what it is called here,
            // because that is what this job now is: work waiting for someone to
            // run it. `Paused` would be a claim about a worker holding station,
            // and the worker is the thing that has just gone away.
            ControlState::Abandoned => JobState::Queued,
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
        if !settled.is_terminal() {
            record.running = false;
        }
        record.state = settled;
        shared.touch(&mut jobs, id)
    };
    if settled.is_terminal() {
        arm_terminal_job(shared, id);
        if let Some(record) = lock(&shared.jobs).get_mut(&id) {
            record.running = false;
        }
    }
    if let Some(event) = event {
        (shared.sink)(event);
    }
    shared.changed.notify_all();
    start_next(shared);
}

/// The job stopped in a state the worker already set (parked, or failed under
/// a stop-on-error policy).
fn mark_stopped(shared: &Arc<Shared>, id: u64) {
    let terminal = {
        let jobs = lock(&shared.jobs);
        jobs.get(&id)
            .is_some_and(|record| record.state.is_terminal())
    };
    if terminal {
        let _ = journal_write(shared, |journal| {
            journal.terminal(JobId::new(id), JobState::Failed)
        });
        arm_terminal_job(shared, id);
    }
    let event = {
        let mut jobs = lock(&shared.jobs);
        let Some(record) = jobs.get_mut(&id) else {
            return;
        };
        record.running = false;
        terminal.then(|| shared.touch(&mut jobs, id)).flatten()
    };
    if let Some(event) = event {
        (shared.sink)(event);
    }
    shared.changed.notify_all();
    start_next(shared);
}

/// Whether this record is one a worker may be started for.
///
/// Queued, nobody on it, and not abandoned.
///
/// The third clause is the one that needs saying. An abandoned job settles as
/// `Queued` (see [`finish`]) while its control switch still says stop, so
/// without this the next `start_next` would hand it straight to a new worker,
/// which would read the switch, settle it as `Queued` again, and start another
/// — a thread-spawning loop that ends only with the process.
///
/// Deliberately **not** "the switch says `Run`", which is the wider rule it
/// looks like it should be. A job that was paused while parked is unparked by
/// `resolve_conflict` and then reaches `Paused` only because a worker is
/// started for it, reads the pause, and settles it: starting jobs whose switch
/// says pause is how a pause is honoured, not a bug. Cancellation is excluded
/// by the record's own terminal state instead.
fn startable(record: &JobRecord) -> bool {
    record.state == JobState::Queued
        && !record.running
        && !record.awaiting_resume
        && record.control.state() != ControlState::Abandoned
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
            .find(|(_, record)| startable(record))
            .map(|(id, _)| *id)
    };
    let Some(id) = next else { return };
    {
        let mut jobs = lock(&shared.jobs);
        if jobs.values().filter(|record| record.running).count() >= shared.max_concurrent {
            return;
        }
        match jobs.get_mut(&id) {
            Some(record) if startable(record) => {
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

/// [`effective_policy`]'s precedence, pinned where it can be reached.
///
/// **FINDING-15.** `tests/conflicts.rs` carried a
/// `a_single_decision_overrides_a_standing_apply_to_all` that could not fail:
/// inverting [`effective_policy`] to `for_the_rest.or(once)` left every test
/// in `helm-ops`, `helm-core` and `helm-cli` green, because the test asserted
/// a skip count that holds under both orderings. Its own comment conceded it
/// never reached the case.
///
/// It could not reach it from outside the crate, and neither can anything
/// else: [`Engine::resolve_conflict`] is the only way to set either field, it
/// refuses a job that is not parked, and a job with `for_the_rest` in force
/// never parks again — [`effective_policy`] hands the runner that decision's
/// policy, and only `Ask` parks (`runner::resolve`). So the state the rule
/// arbitrates — both fields set at once — is not reachable through the public
/// API today, which is exactly why the rule is easy to invert unnoticed and
/// why the guard has to live in here, next to the function it is about.
///
/// The standing decision is therefore installed directly on the record — the
/// one thing borrowed from the private side, and the same single field
/// `resolve_conflict(.., apply_to_all = true)` sets; the un-parking that call
/// also does is left to the public call that follows. Everything after it is
/// the shipped path: the one-shot arrives through the public
/// `resolve_conflict`, a real worker reads [`effective_policy`] when it takes
/// the item, and the assertions are what the destination holds afterwards.
#[cfg(test)]
mod conflict_precedence_tests {
    use super::*;
    use crate::job::JobRequest;
    use helm_testkit::FakeVfs;
    use helm_vfs::VPath;

    fn vp(path: &str) -> VPath {
        VPath::parse(path).expect("valid test path")
    }

    fn read(vfs: &FakeVfs, path: &str) -> Vec<u8> {
        vfs.read(&vp(path))
            .expect("read must open")
            .read_to_end()
            .expect("read must drain")
    }

    /// A one-shot decision taken while an apply-to-all is already standing
    /// governs the item it was given about — and only that item.
    ///
    /// Both halves discriminate the two orderings. Under
    /// `for_the_rest.or(once)` the first item is overwritten instead of
    /// skipped (`/dst/a.txt` becomes `mine-a`, `skipped` stays 0), which is
    /// the more specific instruction being the one that is ignored — with a
    /// file destroyed to show for it. The second item pins the other side of
    /// the same rule: the one-shot is spent at the item boundary, so the
    /// standing decision governs again and `/dst/b.txt` *is* overwritten.
    #[test]
    fn a_one_shot_decision_outranks_a_standing_apply_to_all_for_its_item_only() {
        let vfs = Arc::new(
            FakeVfs::builder()
                .file_with_content("/a.txt", b"mine-a".to_vec())
                .file_with_content("/b.txt", b"mine-b".to_vec())
                .dir("/dst")
                .file_with_content("/dst/a.txt", b"theirs-a".to_vec())
                .file_with_content("/dst/b.txt", b"theirs-b".to_vec())
                .build(),
        );
        let engine = Engine::new(Arc::clone(&vfs) as Arc<_>, |_| {});

        let id = engine
            .submit(JobSpec::new(
                JobRequest::Copy {
                    sources: vec![vp("/a.txt"), vp("/b.txt")],
                    destination: vp("/dst"),
                },
                ConflictPolicy::Ask,
            ))
            .expect("submit");
        assert_eq!(engine.wait(id), Some(JobState::AwaitingDecision));

        // The standing decision, installed on the parked record exactly as
        // `resolve_conflict(.., true)` would have written it — see this
        // module's doc comment for why it cannot be installed by calling it.
        {
            let mut jobs = lock(&engine.shared.jobs);
            let record = jobs.get_mut(&id.get()).expect("the parked job");
            record.for_the_rest = Some(ConflictDecision::Overwrite);
        }

        // The one-shot, through the public path, answering the collision the
        // job is actually parked on.
        engine
            .resolve_conflict(id, ConflictDecision::Skip, false)
            .expect("resolve");
        // Settled first, asserted last: what the destination holds is the
        // claim this test is making, and it should be what a failure says.
        let settled = engine.wait(id).expect("the job must settle");

        assert_eq!(
            read(&vfs, "/dst/a.txt"),
            b"theirs-a",
            "the one-shot Skip was the closer instruction and must decide this \
             item — an Overwrite here means the standing decision won"
        );
        assert_eq!(
            engine.job(id).expect("job").skipped,
            1,
            "the item the one-shot skipped must be counted as skipped"
        );
        assert_eq!(
            read(&vfs, "/dst/b.txt"),
            b"mine-b",
            "the one-shot is spent at the item boundary: the next collision is \
             governed by the standing apply-to-all again"
        );
        assert_eq!(
            settled,
            JobState::CompletedWithErrors,
            "a job that skipped an item does not end clean"
        );
    }
}

#[cfg(test)]
mod mount_use_tests {
    use super::*;
    use crate::{JobRequest, JobSpec};
    use helm_testkit::FakeVfs;
    use helm_vfs::VPath;
    fn vp(path: &str) -> VPath {
        VPath::parse(path).expect("path")
    }
    #[test]
    fn disconnect_mount_guard_includes_parked_sources_but_not_siblings_or_terminal_jobs() {
        let vfs = Arc::new(
            FakeVfs::builder()
                .dir("/nas/Storage")
                .file_with_content("/nas/Storage/a", vec![1])
                .dir("/dst")
                .file_with_content("/dst/a", vec![2])
                .build(),
        );
        let engine = Engine::new(vfs, |_| {});
        let id = engine
            .submit(JobSpec::new(
                JobRequest::Copy {
                    sources: vec![vp("/nas/Storage/a")],
                    destination: vp("/dst"),
                },
                ConflictPolicy::Ask,
            ))
            .expect("submit");
        assert_eq!(engine.wait(id), Some(JobState::AwaitingDecision));
        assert_eq!(engine.job_using_path(&vp("/nas/Storage")), Some(id));
        assert_eq!(engine.job_using_path(&vp("/dst")), Some(id));
        assert_eq!(engine.job_using_path(&vp("/nas/Public")), None);
        assert_eq!(engine.job_using_path(&vp("/nas/Stor")), None);
        // Submission scans before queue insertion, but Move retains a shallow
        // plan. Inspect each request shape, including archive children and
        // either side of a rename.
        for request in [
            JobRequest::Move {
                sources: vec![vp("/nas/Storage/a")],
                destination: vp("/dst"),
            },
            JobRequest::Pack {
                sources: vec![vp("/dst/a")],
                destination: vp("/nas/Storage/archive.zip"),
            },
            JobRequest::Delete {
                targets: vec![vp("/nas/Storage/archive.zip/member")],
                recursive: true,
            },
            JobRequest::Trash {
                targets: vec![vp("/nas/Storage/a")],
            },
            JobRequest::Rename {
                from: vp("/dst/a"),
                to: vp("/nas/Storage/b"),
            },
            JobRequest::MultiRename {
                pairs: vec![(vp("/nas/Storage/a"), vp("/dst/b"))],
            },
            JobRequest::Mkdir {
                path: vp("/nas/Storage/new"),
            },
            JobRequest::CreateFile {
                path: vp("/nas/Storage/new"),
            },
        ] {
            {
                let mut jobs = lock(&engine.shared.jobs);
                let record = jobs.get_mut(&id.get()).expect("job");
                record.spec.request = request;
                record.state = JobState::Queued;
                record.items.clear();
            }
            assert_eq!(engine.job_using_path(&vp("/nas/Storage")), Some(id));
            assert_eq!(engine.job_using_path(&vp("/nas/Public")), None);
        }
        {
            let mut jobs = lock(&engine.shared.jobs);
            let record = jobs.get_mut(&id.get()).expect("job");
            record.spec.request = JobRequest::Undo {
                source_job_id: JobId::new(900),
            };
            record.reverse_items = Some(vec![crate::ReversePlanItem::Relocate {
                source: crate::EffectPath::new(
                    crate::ProviderIdentity::new("fixture"),
                    vp("/dst/a"),
                ),
                destination: crate::EffectPath::new(
                    crate::ProviderIdentity::new("fixture"),
                    vp("/nas/Storage/a"),
                ),
                identity: crate::RelocationIdentity::new("fixture-entry").expect("identity"),
                guard_tag: helm_vfs::UndoBackupTag::new("test-guard").expect("tag"),
            }]);
        }
        assert_eq!(engine.job_using_path(&vp("/nas/Storage")), Some(id));
        assert_eq!(engine.job_using_path(&vp("/nas/Public")), None);
        engine.cancel(id).expect("cancel");
        engine.wait(id);
        assert_eq!(engine.job_using_path(&vp("/nas/Storage")), None);
    }
}
