//! What a job is: what was asked for, how it should behave, and what it
//! turned into once scanned.
//!
//! Nothing here executes anything. The types in this module are the vocabulary
//! the rest of the crate speaks, and keeping them free of I/O is what lets the
//! pre-scan, the runner and the journal each be tested without the other two.

use helm_api::JobId;
use helm_vfs::{FileType, VPath};
use serde::{Deserialize, Serialize};

/// What the user asked for, before anything looked at the filesystem.
///
/// One variant per thing a person can mean, rather than one generic
/// "operation" with optional fields: a move's destination is a *directory* to
/// move into, a rename's destination is the *new path* itself, and collapsing
/// the two would force every caller to synthesize the difference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobRequest {
    /// Copy each source into `destination`, which must be a directory.
    Copy {
        sources: Vec<VPath>,
        destination: VPath,
    },
    /// Move each source into `destination`, which must be a directory.
    Move {
        sources: Vec<VPath>,
        destination: VPath,
    },
    /// Delete each target.
    ///
    /// `recursive` is the user's intent, not a per-call flag: the engine walks
    /// the tree itself and removes leaves first, because a single recursive
    /// provider call would report no progress and could not be cancelled
    /// partway. With `recursive` false, a populated directory is refused —
    /// caught during the scan, so the job fails before it removes anything.
    Delete {
        targets: Vec<VPath>,
        recursive: bool,
    },
    /// Rename one entry in place, to a full destination path.
    Rename { from: VPath, to: VPath },
    /// Create one directory. Not recursive: the parent must exist, matching
    /// [`helm_vfs::VfsProvider::mkdir`].
    Mkdir { path: VPath },
}

impl JobRequest {
    /// A short, stable label for logs, journal records and error messages.
    pub fn verb(&self) -> &'static str {
        match self {
            Self::Copy { .. } => "copy",
            Self::Move { .. } => "move",
            Self::Delete { .. } => "delete",
            Self::Rename { .. } => "rename",
            Self::Mkdir { .. } => "mkdir",
        }
    }
}

/// What to do when a destination already exists.
///
/// Deliberately **no `Default`**. `ARCHITECTURE.md` §5.4 requires that a job
/// never silently overwrites, and the way that promise erodes is a default
/// that quietly does more (overwrite) or less (skip) than the caller meant.
/// Every submitter states this, and a submitter that has no opinion has not
/// thought about it yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictPolicy {
    /// Park the job and wait for a decision. Correct for an interactive
    /// frontend; a caller that cannot answer will park forever, which is
    /// visible as a parked job rather than hidden as a hang.
    Ask,
    /// Replace the existing destination.
    Overwrite,
    /// Leave the destination alone and record the item as skipped.
    Skip,
    /// Write beside it under a deterministically derived name.
    Rename,
    /// Record the item as failed and touch nothing.
    Fail,
}

/// What a caller answers a parked job with.
///
/// The four resolutions, and deliberately **not** [`ConflictPolicy`]: `Ask` is
/// not an answer, and a type that could carry it would let a frontend resolve
/// a parked job by parking it again.
///
/// Plain data by construction. The engine cannot ask — there may be a socket
/// between it and whoever could answer (ADR-0004) — so a decision arrives the
/// same way any other command does, naming the job it settles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictDecision {
    /// Replace the existing destination.
    Overwrite,
    /// Leave it alone and record the item as skipped.
    Skip,
    /// Write beside it under a deterministically derived name.
    Rename,
    /// Record the item as failed and touch nothing.
    Fail,
}

impl ConflictDecision {
    /// The policy that behaves the way this decision says.
    pub fn as_policy(self) -> ConflictPolicy {
        match self {
            Self::Overwrite => ConflictPolicy::Overwrite,
            Self::Skip => ConflictPolicy::Skip,
            Self::Rename => ConflictPolicy::Rename,
            Self::Fail => ConflictPolicy::Fail,
        }
    }
}

/// What to do when an item fails for a reason that is not a conflict.
///
/// This one *does* have a default, and the asymmetry with [`ConflictPolicy`]
/// is deliberate: continuing past a failure is what a file manager has always
/// done — one unreadable file out of three hundred should not abandon the
/// other two hundred and ninety-nine — and the outcome stays visible because
/// the job ends in a terminal state that says errors occurred.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ErrorPolicy {
    /// Record the failure and carry on with the remaining items.
    #[default]
    Continue,
    /// Stop the job at the first failure.
    Stop,
}

/// A submitted job: what was asked for, and how it should behave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobSpec {
    pub request: JobRequest,
    pub conflict_policy: ConflictPolicy,
    pub error_policy: ErrorPolicy,
}

impl JobSpec {
    /// A spec with the caller's conflict policy and the default error policy.
    pub fn new(request: JobRequest, conflict_policy: ConflictPolicy) -> Self {
        Self {
            request,
            conflict_policy,
            error_policy: ErrorPolicy::default(),
        }
    }

    /// Override the error policy.
    pub fn with_error_policy(mut self, policy: ErrorPolicy) -> Self {
        self.error_policy = policy;
        self
    }
}

/// Where a job is in its life.
///
/// The two completed variants are separate on purpose. A caller that cannot
/// tell "finished" from "finished, having skipped four files it could not
/// read" will report success for both, and the second is the one a user needs
/// to hear about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobState {
    /// Accepted, scanned, not yet started.
    Queued,
    /// A worker is executing its items.
    Running,
    /// Stopped at an item boundary at the caller's request; resumable.
    Paused,
    /// Stopped on a collision the policy did not settle; waiting for a
    /// decision to arrive as a command.
    AwaitingDecision,
    /// Every item succeeded.
    Completed,
    /// Every item was attempted; at least one failed or was skipped.
    CompletedWithErrors,
    /// The job stopped before attempting every item.
    Failed,
    /// Stopped at the caller's request; the remaining items were not started.
    Cancelled,
}

impl JobState {
    /// True once the job will not change state again on its own.
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::CompletedWithErrors | Self::Failed | Self::Cancelled
        )
    }

    /// True for the one terminal state that means "nothing went wrong".
    ///
    /// The single place the clean/not-clean question is answered, so a caller
    /// cannot get it right for `Completed` and wrong for
    /// [`Self::CompletedWithErrors`] by writing the match itself.
    pub fn is_clean_success(self) -> bool {
        matches!(self, Self::Completed)
    }
}

/// What one item of a plan does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemAction {
    /// Create a directory at the target, which must not already exist.
    ///
    /// What an explicit "new directory" means: a user who types a name that is
    /// already taken wants to be told, not quietly handed the existing one.
    CreateDir,
    /// Make sure the target *is* a directory, creating it if it is not there.
    ///
    /// What reproducing a tree means. Copying `src/` into a destination that
    /// already holds `src/` merges into it — no data is lost by a directory
    /// that already exists, and every file landing inside still gets its own
    /// collision check. An existing **file** at the target is still a
    /// conflict, because that one cannot be satisfied without destroying
    /// something.
    ///
    /// Split from [`Self::CreateDir`] rather than decided by a flag: the two
    /// make different promises about what the target may already be, and a
    /// boolean would have to be read back to the caller's intent at every
    /// site that consumed it.
    EnsureDir,
    /// Copy the source's bytes to the target.
    CopyFile,
    /// Move the source to the target — by rename where the provider can, by
    /// copy-then-delete where it cannot.
    MoveEntry,
    /// Remove the target. Emitted after everything beneath it, so a directory
    /// is always empty by the time its own item runs.
    Remove,
}

impl ItemAction {
    /// Whether this action reads from a source entry.
    pub fn has_source(self) -> bool {
        matches!(self, Self::CopyFile | Self::MoveEntry)
    }

    /// Whether this action puts a directory at its target.
    pub fn makes_directory(self) -> bool {
        matches!(self, Self::CreateDir | Self::EnsureDir)
    }
}

/// An entry already present where an item's target would land.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collision {
    /// What kind of entry is in the way — a caller resolving the conflict
    /// needs it, because replacing a file and replacing a directory are not
    /// the same decision.
    pub existing: FileType,
    /// Its size, for a frontend that wants to show what is about to be lost.
    pub size: u64,
}

/// One unit of work, and the unit at which progress and checkpoints happen.
///
/// Constructed through the associated functions rather than field-by-field, so
/// that "a `CreateDir` with a source" and "a `CopyFile` without one" are
/// unrepresentable instead of merely wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanItem {
    action: ItemAction,
    source: Option<VPath>,
    target: VPath,
    bytes: u64,
    collision: Option<Collision>,
    guarded: bool,
}

impl PlanItem {
    /// Create a directory at `target`, which must not already exist.
    pub fn create_dir(target: VPath) -> Self {
        Self {
            action: ItemAction::CreateDir,
            source: None,
            target,
            bytes: 0,
            collision: None,
            guarded: false,
        }
    }

    /// Make sure `target` is a directory, tolerating one that already is.
    pub fn ensure_dir(target: VPath) -> Self {
        Self {
            action: ItemAction::EnsureDir,
            source: None,
            target,
            bytes: 0,
            collision: None,
            guarded: false,
        }
    }

    /// Copy `source` to `target`, `bytes` long.
    pub fn copy_file(source: VPath, target: VPath, bytes: u64) -> Self {
        Self {
            action: ItemAction::CopyFile,
            source: Some(source),
            target,
            bytes,
            collision: None,
            guarded: false,
        }
    }

    /// Move `source` to `target`.
    ///
    /// `bytes` is the entry's own size, which for a directory is not the size
    /// of its contents: a move is planned shallowly because it may well be a
    /// rename, and walking a hundred thousand entries to discover that they
    /// are about to move three bytes sideways would cost more than the move.
    /// A move that falls back to copy-then-delete expands into a sub-plan when
    /// it does so.
    pub fn move_entry(source: VPath, target: VPath, bytes: u64) -> Self {
        Self {
            action: ItemAction::MoveEntry,
            source: Some(source),
            target,
            bytes,
            collision: None,
            guarded: false,
        }
    }

    /// Remove `target`.
    pub fn remove(target: VPath, bytes: u64) -> Self {
        Self {
            action: ItemAction::Remove,
            source: None,
            target,
            bytes,
            collision: None,
            guarded: false,
        }
    }

    /// Do this only if nothing in the job has failed or been skipped yet.
    ///
    /// Exists for one case, and that case is a data-loss bug caught by the
    /// test written to catch it: a cross-device move expands into copies
    /// followed by removals, and under the default continue-past-errors policy
    /// the removals ran even when their copies had not. The source of a file
    /// that failed to copy was deleted anyway.
    ///
    /// Deliberately coarse — it asks about the *job*, not about this item's
    /// own counterpart. A finer dependency would be more precise and would
    /// have to be right; this errs toward keeping a source that did not need
    /// keeping, which is the direction a file manager should err in.
    pub fn guarded(mut self) -> Self {
        self.guarded = true;
        self
    }

    /// Whether this item is conditional on a clean run so far.
    pub fn is_guarded(&self) -> bool {
        self.guarded
    }

    /// Record that something already exists where this item would land.
    pub fn with_collision(mut self, collision: Collision) -> Self {
        self.collision = Some(collision);
        self
    }

    pub fn action(&self) -> ItemAction {
        self.action
    }

    /// The entry this item reads from, for the actions that have one.
    pub fn source(&self) -> Option<&VPath> {
        self.source.as_ref()
    }

    /// Where the item's effect lands: the path created, written or removed.
    pub fn target(&self) -> &VPath {
        &self.target
    }

    /// The item's contribution to the job's byte total.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// What the scan found already occupying [`Self::target`], if anything.
    ///
    /// Advisory, never authoritative: the filesystem moves between the scan
    /// and the write, so the runner checks again. A `None` here does not
    /// promise the target is free, and that is the whole reason the check is
    /// repeated rather than cached.
    pub fn collision(&self) -> Option<&Collision> {
        self.collision.as_ref()
    }
}

/// Something the scan could not read, recorded rather than raised.
///
/// One unreadable subdirectory must not abort planning the other four hundred
/// entries — but it must not vanish either, or a job would silently copy less
/// than it was asked to and report success.
#[derive(Debug, Clone)]
pub struct ScanError {
    pub path: VPath,
    pub error: helm_vfs::VfsError,
}

/// Everything a job will do, in the order it will do it.
#[derive(Debug, Clone, Default)]
pub struct Plan {
    items: Vec<PlanItem>,
    scan_errors: Vec<ScanError>,
}

impl Plan {
    pub fn new(items: Vec<PlanItem>, scan_errors: Vec<ScanError>) -> Self {
        Self { items, scan_errors }
    }

    pub fn items(&self) -> &[PlanItem] {
        &self.items
    }

    /// What the scan could not read. Non-empty means the job will do less than
    /// was asked, and the caller is entitled to know before it starts.
    pub fn scan_errors(&self) -> &[ScanError] {
        &self.scan_errors
    }

    pub fn item_count(&self) -> u64 {
        self.items.len() as u64
    }

    /// Total bytes the plan expects to move.
    ///
    /// Saturating rather than wrapping: a sum that silently wrapped would make
    /// a progress bar run backwards, and the arithmetic is not worth a panic
    /// in a crate that denies them.
    pub fn total_bytes(&self) -> u64 {
        self.items
            .iter()
            .fold(0u64, |sum, item| sum.saturating_add(item.bytes))
    }

    /// Items whose target was already occupied when the scan ran.
    pub fn collisions(&self) -> impl Iterator<Item = &PlanItem> {
        self.items.iter().filter(|item| item.collision.is_some())
    }
}

/// A job as the queue holds it.
#[derive(Debug, Clone)]
pub struct Job {
    pub id: JobId,
    pub spec: JobSpec,
    pub plan: Plan,
    pub state: JobState,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vp(path: &str) -> VPath {
        VPath::parse(path).expect("valid test path")
    }

    #[test]
    fn exactly_four_states_are_terminal() {
        let all = [
            JobState::Queued,
            JobState::Running,
            JobState::Paused,
            JobState::AwaitingDecision,
            JobState::Completed,
            JobState::CompletedWithErrors,
            JobState::Failed,
            JobState::Cancelled,
        ];
        let terminal: Vec<_> = all.iter().filter(|s| s.is_terminal()).copied().collect();
        assert_eq!(
            terminal,
            vec![
                JobState::Completed,
                JobState::CompletedWithErrors,
                JobState::Failed,
                JobState::Cancelled
            ]
        );
    }

    /// The distinction the whole two-variant design exists for.
    #[test]
    fn completed_with_errors_is_terminal_but_not_a_clean_success() {
        assert!(JobState::CompletedWithErrors.is_terminal());
        assert!(!JobState::CompletedWithErrors.is_clean_success());
        assert!(JobState::Completed.is_clean_success());
        assert_ne!(JobState::Completed, JobState::CompletedWithErrors);
    }

    #[test]
    fn no_non_terminal_state_claims_a_clean_success() {
        for state in [
            JobState::Queued,
            JobState::Running,
            JobState::Paused,
            JobState::AwaitingDecision,
        ] {
            assert!(!state.is_clean_success(), "{state:?} is not finished");
        }
    }

    /// The asymmetry between the two policies, pinned so that adding a
    /// `Default` for `ConflictPolicy` later has to delete this test and say
    /// why.
    #[test]
    fn only_the_error_policy_has_a_default() {
        assert_eq!(ErrorPolicy::default(), ErrorPolicy::Continue);
        let spec = JobSpec::new(JobRequest::Mkdir { path: vp("/d") }, ConflictPolicy::Fail);
        assert_eq!(spec.error_policy, ErrorPolicy::Continue);
        assert_eq!(spec.conflict_policy, ConflictPolicy::Fail);
    }

    #[test]
    fn the_error_policy_is_overridable_on_the_spec() {
        let spec = JobSpec::new(JobRequest::Mkdir { path: vp("/d") }, ConflictPolicy::Ask)
            .with_error_policy(ErrorPolicy::Stop);
        assert_eq!(spec.error_policy, ErrorPolicy::Stop);
    }

    #[test]
    fn every_request_names_itself() {
        let requests = [
            JobRequest::Copy {
                sources: vec![vp("/a")],
                destination: vp("/b"),
            },
            JobRequest::Move {
                sources: vec![vp("/a")],
                destination: vp("/b"),
            },
            JobRequest::Delete {
                targets: vec![vp("/a")],
                recursive: true,
            },
            JobRequest::Rename {
                from: vp("/a"),
                to: vp("/b"),
            },
            JobRequest::Mkdir { path: vp("/a") },
        ];
        let verbs: Vec<_> = requests.iter().map(JobRequest::verb).collect();
        assert_eq!(verbs, vec!["copy", "move", "delete", "rename", "mkdir"]);
    }

    #[test]
    fn only_source_bearing_actions_report_a_source() {
        assert!(!ItemAction::CreateDir.has_source());
        assert!(!ItemAction::EnsureDir.has_source());
        assert!(ItemAction::CopyFile.has_source());
        assert!(ItemAction::MoveEntry.has_source());
        assert!(!ItemAction::Remove.has_source());
    }

    /// The constructors are the only way to build an item, so this holds by
    /// construction — which is the point of asserting it once here rather than
    /// trusting every future call site.
    #[test]
    fn a_constructed_item_agrees_with_its_own_action_about_having_a_source() {
        let items = [
            PlanItem::create_dir(vp("/d")),
            PlanItem::ensure_dir(vp("/d")),
            PlanItem::copy_file(vp("/a"), vp("/b"), 10),
            PlanItem::move_entry(vp("/a"), vp("/b"), 10),
            PlanItem::remove(vp("/a"), 10),
        ];
        for item in &items {
            assert_eq!(
                item.source().is_some(),
                item.action().has_source(),
                "{:?} disagrees with its action about carrying a source",
                item.action()
            );
        }
    }

    #[test]
    fn a_plan_sums_its_bytes_and_counts_its_items() {
        let plan = Plan::new(
            vec![
                PlanItem::create_dir(vp("/d")),
                PlanItem::copy_file(vp("/a"), vp("/d/a"), 100),
                PlanItem::copy_file(vp("/b"), vp("/d/b"), 250),
            ],
            Vec::new(),
        );
        assert_eq!(plan.item_count(), 3);
        assert_eq!(plan.total_bytes(), 350);
    }

    /// A file manager copies files larger than any plausible sum, and a
    /// progress total that wrapped would run backwards rather than fail.
    #[test]
    fn a_byte_total_that_would_overflow_saturates_instead_of_wrapping() {
        let plan = Plan::new(
            vec![
                PlanItem::copy_file(vp("/a"), vp("/x"), u64::MAX),
                PlanItem::copy_file(vp("/b"), vp("/y"), 4096),
            ],
            Vec::new(),
        );
        assert_eq!(plan.total_bytes(), u64::MAX);
    }

    #[test]
    fn a_plan_reports_only_the_items_that_collided() {
        let collision = Collision {
            existing: FileType::File,
            size: 7,
        };
        let plan = Plan::new(
            vec![
                PlanItem::copy_file(vp("/a"), vp("/d/a"), 1),
                PlanItem::copy_file(vp("/b"), vp("/d/b"), 1).with_collision(collision.clone()),
            ],
            Vec::new(),
        );
        let names: Vec<String> = plan.collisions().map(|i| i.target().display()).collect();
        assert_eq!(names, vec!["/d/b".to_owned()]);
        assert_eq!(
            plan.items()[1].collision(),
            Some(&collision),
            "the collision must carry what is in the way, not merely that something is"
        );
    }
}
