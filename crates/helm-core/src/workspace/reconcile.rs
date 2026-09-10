//! Captured operation intent, and terminal-outcome reconciliation of the
//! marks it was submitted with (`selection-model` / `workspace-session`).
//!
//! # Why a capture is needed at all
//! A per-file outcome row (`helm_ops::FileOutcomeRow::Settled`) names the
//! item's **destination** — `PlanItem::target()`, the path that was created
//! or written — and nothing else. It carries neither the source path nor an
//! [`EntryId`]. So once a source and its destination are spelled differently
//! (a rename, a rename-on-collision, a cross-provider naming difference)
//! nothing in the outcome can answer "which marked source is this row
//! about". The pairing has to be recorded at submission, where both halves
//! are still known, which is what [`Workspace::plan_operation_capture`] does.
//!
//! # What reconciliation is allowed to do
//! Exactly one thing: remove the mark of a captured source the job's outcome
//! *proves* succeeded, and only while the tab's enumeration epoch, selection
//! revision and context revision are still the ones the capture recorded.
//! "Not proven succeeded" always means "leave it marked".
//!
//! Proof comes in two shapes — see [`Proof`]:
//!
//! - **The whole job.** The job reached a clean terminal state, which the
//!   engine grants only when it recorded no failure and skipped nothing, so
//!   every captured source succeeded.
//! - **One row at a time.** Otherwise, only a captured destination carrying
//!   an explicit [`FileOutcomeResult::Succeeded`] row is proven. A `Failed`
//!   row, a `Skipped` row, a `Pending` row, an `Expired` row (the retention
//!   limit talking, not an outcome) and a source with no row at all (what a
//!   cancelled job leaves behind) all keep their marks.
//!
//! ## Directory sources, and what "unprovable" costs
//! The engine emits **no** per-file outcome row for a directory-shaped plan
//! item — a copy's `ensure_dir`, a directory move/rename, a directory remove
//! (`helm_ops`' `is_file_item`). So per-row proof can never reach a marked
//! *directory*, which is one of the most ordinary things a user marks. The
//! whole-job path is what covers it: a clean copy of `photos/` clears its
//! mark. A job that did **not** finish clean falls back to per-row proof, and
//! there a directory source genuinely cannot be proven — its mark stays,
//! alongside whatever else that job failed or skipped.
//!
//! The same split explains the retention residue. The engine keeps at most
//! `helm_ops::MAX_FILE_OUTCOMES_PER_JOB` rows per job (and
//! `MAX_FILE_OUTCOMES_PER_ENGINE` across all jobs), evicting oldest-first into
//! `FileOutcomeRow::Expired`. A **clean** job is unaffected — it is proven in
//! aggregate, whatever became of its rows. A job larger than that cap that did
//! not finish clean reconciles only the sources whose rows survived eviction;
//! the rest keep their marks, because nothing proves them. That is why
//! [`MAX_CAPTURED_SOURCES`] may exceed the engine's row retention: the bound
//! is on what may be *captured*, not on what any single evidence path can
//! prove.
//!
//! Reconciliation never *adds* a mark and never moves the cursor, so a rescan
//! that cleared the tab's marks the ordinary way ([`super::Tab::adopt_epoch_of`])
//! stays cleared: a same-name replacement is never silently re-selected.
//!
//! # Where it runs
//! [`Workspace::reconcile_completed_operations`] is pulled, not pushed. The
//! engine reports a finished job as a bare invalidation
//! (`TaggedEvent::Job`) on a sink that holds no `&mut Workspace`, so this
//! hangs off the panel poll (`Workspace::query_list_window`) the same lazy way
//! `Tab::sync_enumeration_epoch` and `Tab::try_rebind_pending` do — the
//! earliest moment after a `JobUpdated` at which a frontend, `helm-cli`
//! included, asks for rows.
//!
//! That makes the panel poll the ONLY trigger, which is an ordering
//! assumption worth stating: any other reader of selection state — the
//! selection summary, a status bar, `Query::Workspace` — sees the
//! pre-reconciliation marks until the next `Query::ListWindow` on that
//! workspace. Frontends poll the window continuously, so in practice the gap
//! is one frame; a caller that reads marks *without* ever polling a window
//! calls [`Workspace::reconcile_completed_operations`] itself.
//!
//! # Bounds
//! The captured source membership lives here, beside the job, and never
//! crosses the frontend API: the report a caller gets back carries counts,
//! not paths (repo rule P1 — frontends hold windows, not full sets).
//! [`MAX_CAPTURED_OPERATIONS`] captures are retained, each holding at most
//! [`MAX_CAPTURED_SOURCES`] pairings, and a capture is dropped as soon as its
//! job record is gone or it has reconciled once.

use std::collections::{HashMap, HashSet};

use helm_api::{JobId, JobState, Row, TabId};
use helm_ops::{FileOutcomeResult, FileOutcomeRow, MAX_FILE_OUTCOME_WINDOW};
use helm_vfs::{VPath, VfsName};

use crate::command::PaneSide;
use crate::error::{CoreError, Result};
use crate::listing::EntryId;

use super::tab::Tab;
use super::Workspace;

/// Largest number of source→destination pairings one captured operation
/// keeps. A job carrying more than this reconciles the pairings it kept; the
/// rest simply stay marked, which is the same safe direction every other
/// "not proven" case takes.
///
/// Deliberately larger than `helm_ops::MAX_FILE_OUTCOMES_PER_JOB`: a clean
/// job is proven in aggregate, so its whole captured set reconciles however
/// many rows the engine retained. Only an unclean job of this size is limited
/// by row retention — see the module docs' retention-residue paragraph.
pub const MAX_CAPTURED_SOURCES: usize = 4096;

/// Largest number of captured operations one workspace holds at once, oldest
/// dropped first. A dropped capture reconciles nothing — its marks stay.
pub const MAX_CAPTURED_OPERATIONS: usize = 16;

/// Largest number of outcome rows one reconciliation pages through. A job
/// with more file-shaped items than this reconciles what it found; anything
/// beyond stays marked rather than turning the panel poll into an unbounded
/// scan.
const MAX_RECONCILED_ROWS: u64 = 8192;

/// One marked source and where the accepted operation was going to put it.
///
/// The destination is kept as the string an outcome row spells it with
/// (`PlanItem::target().display()`), because that is what the comparison is
/// actually against — storing a `VPath` would mean re-rendering it on every
/// row of every page.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CapturedSource {
    entry: EntryId,
    destination: String,
}

/// Everything an accepted operation knew about the marks it carried, minus
/// the job id the engine has not handed back yet.
///
/// Built before `Engine::submit`, filed after it — the two-step exists so a
/// capture is never built from a workspace that has already moved on, and so
/// a refused submission leaves nothing behind.
pub(crate) struct PendingCapture {
    tab: TabId,
    epoch: u64,
    selection_revision: u64,
    context_revision: u64,
    cursor_index: Option<u64>,
    /// Whether `request` was a `Copy` — the only shape whose successful
    /// reconciliation may also write a [`PreviousSelection`] snapshot (design
    /// decision 3: "one previous **completed-copy** selection", not Move/
    /// Delete/Rename).
    is_copy: bool,
    sources: Vec<CapturedSource>,
}

/// A [`PendingCapture`] with the id the engine answered with.
pub(super) struct CapturedOperation {
    job: JobId,
    tab: TabId,
    epoch: u64,
    selection_revision: u64,
    context_revision: u64,
    cursor_index: Option<u64>,
    is_copy: bool,
    sources: Vec<CapturedSource>,
}

/// What one captured operation's terminal reconciliation did — and, when it
/// did nothing, which guard refused it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconciliationOutcome {
    /// The capture still described the tab, so proven-succeeded marks were
    /// cleared. `cleared` may still be `0` when nothing was proven.
    Applied,
    /// The user's marks moved on while the job ran. Newer input wins.
    SupersededBySelection,
    /// The user moved the cursor, re-sorted, filtered or navigated. Newer
    /// input wins.
    SupersededByContext,
    /// A rescan re-enumerated the tab, so every captured [`EntryId`] is dead.
    /// Never resolved by basename instead — see the module docs.
    SupersededByEpoch,
    /// The originating tab was closed.
    TabGone,
}

/// The bounded answer to "what did this job's completion do to the marks".
///
/// Counts, never paths: the captured source set stays in core.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OperationReconciliation {
    pub job: JobId,
    pub tab: TabId,
    pub outcome: ReconciliationOutcome,
    /// Captured sources whose destination has an explicit `Succeeded` row.
    pub succeeded: u64,
    /// Captured sources that were not proven successful — failed, skipped,
    /// still pending, expired, or never reached.
    pub retained: u64,
    /// Marks actually removed. Always `0` unless `outcome` is
    /// [`ReconciliationOutcome::Applied`].
    pub cleared: u64,
    /// The cursor's view position when the operation was accepted — the
    /// "cursor/order position" half of the captured intent.
    pub captured_cursor_index: Option<u64>,
}

/// What a terminal job proves about the sources captured for it.
///
/// Two proof paths, because the engine has two kinds of evidence and only one
/// of them can reach a directory:
///
/// - [`Self::WholeJob`] — the job reached a *clean* terminal state, which the
///   engine grants only when it recorded no failure and skipped nothing (see
///   [`whole_job_proven`]). Nothing was left undone, so every captured source
///   succeeded — files and directories alike, and whether or not its
///   individual row survived retention.
/// - [`Self::Rows`] — anything else. Only a captured destination with an
///   explicit `Succeeded` row is proven, which is exactly as far as per-row
///   evidence can go.
enum Proof {
    WholeJob,
    Rows(HashSet<String>),
}

impl Proof {
    fn covers(&self, source: &CapturedSource) -> bool {
        match self {
            Self::WholeJob => true,
            Self::Rows(found) => found.contains(&source.destination),
        }
    }
}

/// Whether this terminal job proves its whole captured set at once.
///
/// [`JobState::is_clean_success`] is the whole test, and it is a stronger
/// statement than it looks. The engine settles a finished job to `Completed`
/// **only** when it recorded no failure and skipped nothing at all
/// (`helm_ops`' `JobRecord::settle`); anything refused, left alone or
/// abandoned settles `CompletedWithErrors`, `Failed` or `Cancelled` instead.
/// So a `Completed` job did every item it planned, and it planned an item for
/// every source it accepted — a source that could not even be scanned records
/// a failure, which is already not `Completed`.
///
/// Two things this deliberately does **not** consult, both measured rather
/// than assumed:
///
/// - [`helm_ops::FileOutcomes`]' `failed`/`skipped`/`pending` counters. They
///   count *file-shaped* items only — a directory step counts as none — so
///   they are strictly weaker here than the state, which counts every plan
///   item. `Completed` already implies all three are zero.
/// - `FileOutcomes::split_known`. It guards against reading a recovered job's
///   fabricated succeeded/skipped/failed split, which matters to anyone who
///   reads those counters; this reads none of them. A job recovered from a
///   journal still carries its real aggregate skip and failure counts
///   (`JobRecord`'s recovery seeds `skipped` and `failures` from the
///   journal), so its terminal state is honest too.
///
/// `succeeded` is likewise not compared against the captured source count:
/// one directory source expands to many file items and contributes none of
/// its own, so the two numbers have no reason to match even for a job that
/// did everything asked of it.
fn whole_job_proven(state: JobState) -> bool {
    state.is_clean_success()
}

/// Add every destination in `wanted` that `rows` prove succeeded to `found`.
///
/// Restricted to `wanted` on purpose: paging a large job's outcomes must not
/// grow this set past the capture that asked for it.
fn collect_proven(rows: &[FileOutcomeRow], wanted: &HashSet<String>, found: &mut HashSet<String>) {
    for row in rows {
        if let FileOutcomeRow::Settled {
            path,
            result: FileOutcomeResult::Succeeded,
            ..
        } = row
        {
            if wanted.contains(path.as_str()) {
                found.insert(path.clone());
            }
        }
    }
}

/// The captured sources `proof` covers.
fn proven_entries(sources: &[CapturedSource], proof: &Proof) -> Vec<EntryId> {
    sources
        .iter()
        .filter(|source| proof.covers(source))
        .map(|source| source.entry)
        .collect()
}

/// The source→destination pairing a request implies, computed the same way
/// `helm_ops::plan` computes an item's target: a copy/move lands each source
/// under the destination directory by its own basename, a rename lands at the
/// path it names, and a delete "lands" at the path it removes.
///
/// Everything else pairs nothing, and therefore captures nothing — the marks
/// simply stay where the user put them, which is the same safe direction every
/// other "not proven" case takes. That covers requests with no per-source
/// destination at all (`Mkdir`, `CreateFile`, `Pack`, engine-owned undo) and,
/// deliberately, `Trash` and `MultiRename`: their pairing is a one-liner but
/// neither is reachable from a headless fixture here yet (trash needs the
/// platform port; `MultiRename` has no `JobSubmission` variant), so they are
/// left for the unit that can test them rather than shipped unproven.
fn source_destination_pairs(request: &helm_ops::JobRequest) -> Vec<(VPath, VPath)> {
    fn into_directory(destination: &VPath, source: &VPath) -> Option<(VPath, VPath)> {
        let name = source.segments().last()?;
        let mut target = destination.clone();
        target.push(name.clone());
        Some((source.clone(), target))
    }

    match request {
        helm_ops::JobRequest::Copy {
            sources,
            destination,
        }
        | helm_ops::JobRequest::Move {
            sources,
            destination,
        } => sources
            .iter()
            .filter_map(|source| into_directory(destination, source))
            .collect(),
        helm_ops::JobRequest::Delete { targets, .. } => targets
            .iter()
            .map(|target| (target.clone(), target.clone()))
            .collect(),
        helm_ops::JobRequest::Rename { from, to } => vec![(from.clone(), to.clone())],
        _ => Vec::new(),
    }
}

/// The directory `path` sits in, or `None` for a provider root.
fn parent_of(path: &VPath) -> Option<VPath> {
    let segments = path.segments();
    let (_, parent) = segments.split_last()?;
    Some(VPath::from_segments(parent.to_vec()))
}

impl Workspace {
    /// Capture the marks and the view context behind a request that is about
    /// to be submitted, or `None` when there is nothing to reconcile later.
    ///
    /// `None` covers every ordinary "this is not a marked operation" case: a
    /// request shape with no per-source destination, sources that are not in
    /// any open tab, a tab whose ids belong to a superseded enumeration, and
    /// a cursor-only operation with no marks at all. Capturing nothing is
    /// always safe — the marks simply stay where the user put them.
    pub(crate) fn plan_operation_capture(
        &self,
        request: &helm_ops::JobRequest,
    ) -> Option<PendingCapture> {
        let is_copy = matches!(request, helm_ops::JobRequest::Copy { .. });
        let pairs = source_destination_pairs(request);
        let parent = parent_of(&pairs.first()?.0)?;
        let tab = self.tab_showing(&parent)?;
        // One lock hold, refused outright when the ids belong to an
        // enumeration a `Rescan` has superseded (ADR-0011).
        let marked = tab.marked_names_within_epoch()?;
        let by_path: HashMap<String, EntryId> = marked
            .into_iter()
            .map(|(entry, name)| {
                let mut path = tab.path().clone();
                path.push(VfsName::from(name.as_str()));
                (path.display(), entry)
            })
            .collect();

        let mut sources = Vec::new();
        // Deduplicated by `EntryId`: a request may legally name the same
        // source twice (`JobSubmission::Delete { targets }` does not dedupe),
        // and the report counts MARKS, not list entries — two pairings for one
        // mark would report clearing it twice. First pairing wins, which for
        // every shape captured here means the same destination anyway.
        let mut seen: HashSet<EntryId> = HashSet::new();
        for (source, destination) in pairs {
            if sources.len() >= MAX_CAPTURED_SOURCES {
                break;
            }
            if let Some(entry) = by_path.get(&source.display()) {
                if !seen.insert(*entry) {
                    continue;
                }
                sources.push(CapturedSource {
                    entry: *entry,
                    destination: destination.display(),
                });
            }
        }
        if sources.is_empty() {
            return None;
        }
        Some(PendingCapture {
            tab: tab.id(),
            epoch: tab.enumeration_epoch(),
            selection_revision: tab.selection_revision(),
            context_revision: tab.context_revision(),
            cursor_index: tab.cursor_view_index(),
            is_copy,
            sources,
        })
    }

    /// File a planned capture under the id the engine answered with.
    ///
    /// Takes the `Option` so every submission site is one line and a
    /// non-capturing request needs no branch of its own.
    pub(crate) fn record_operation_capture(&mut self, job: JobId, pending: Option<PendingCapture>) {
        let Some(pending) = pending else {
            return;
        };
        if self.operation_captures.len() >= MAX_CAPTURED_OPERATIONS {
            self.operation_captures.remove(0);
        }
        self.operation_captures.push(CapturedOperation {
            job,
            tab: pending.tab,
            epoch: pending.epoch,
            selection_revision: pending.selection_revision,
            context_revision: pending.context_revision,
            cursor_index: pending.cursor_index,
            is_copy: pending.is_copy,
            sources: pending.sources,
        });
    }

    /// Reconcile every captured operation whose job has reached a terminal
    /// state, and report what each one did.
    ///
    /// Called by the panel poll (`Workspace::query_list_window`) so the rows
    /// it answers with are already reconciled; safe to call directly, and
    /// idempotent — a capture reconciles exactly once and is then dropped.
    /// A capture whose job the engine no longer knows is dropped too: nothing
    /// can prove its sources succeeded, so its marks stay for good.
    pub fn reconcile_completed_operations(&mut self) -> Vec<OperationReconciliation> {
        if self.operation_captures.is_empty() {
            return Vec::new();
        }
        let Some(engine) = self.engine.clone() else {
            return Vec::new();
        };
        let captures = std::mem::take(&mut self.operation_captures);
        let mut reports = Vec::new();
        let mut still_running = Vec::new();
        for capture in captures {
            match engine.job(capture.job) {
                Some(summary) if !summary.state.is_terminal() => still_running.push(capture),
                Some(summary) => {
                    let proof = if whole_job_proven(summary.state) {
                        Proof::WholeJob
                    } else {
                        Proof::Rows(proven_destinations(&engine, &capture))
                    };
                    reports.push(self.apply_reconciliation(capture, &proof));
                }
                None => {}
            }
        }
        self.operation_captures = still_running;
        reports
    }

    /// The tab currently showing `path`: the active one if it is, otherwise
    /// the first open tab on either side that is.
    ///
    /// **Ambiguous by construction, and knowingly so.** Two tabs can be open
    /// on the same directory, and the submission seam this is called from
    /// (`import_files_request` / `to_job_request`, both immediately before
    /// `Engine::submit`) carries no tab identity to disambiguate with — a
    /// `JobRequest` is paths and nothing else. Submitting from the *inactive*
    /// one therefore attaches the capture to the active tab's marks.
    ///
    /// Preferring the active tab is the better half of that trade: it is the
    /// tab a keystroke `file.copy` actually read its sources from
    /// (`Workspace::chosen_paths`), which is where the overwhelming majority
    /// of captures come from. And the revision guards bound the damage — the
    /// worst case is clearing a *proven-copied* mark in the wrong pane, never
    /// clearing an unproven one. Threading real tab identity through the seam
    /// is the proper fix and belongs with whoever extends `JobRequest`.
    fn tab_showing(&self, path: &VPath) -> Option<&Tab> {
        let active = self.column(self.active_side()).active();
        if active.path() == path {
            return Some(active);
        }
        [PaneSide::Left, PaneSide::Right]
            .into_iter()
            .find_map(|side| {
                self.column(side)
                    .tabs()
                    .iter()
                    .find(|tab| tab.path() == path)
            })
    }

    /// Apply one terminal capture, or refuse it and say which guard fired.
    fn apply_reconciliation(
        &mut self,
        capture: CapturedOperation,
        proof: &Proof,
    ) -> OperationReconciliation {
        let succeeded = proven_entries(&capture.sources, proof).len() as u64;
        let mut report = OperationReconciliation {
            job: capture.job,
            tab: capture.tab,
            outcome: ReconciliationOutcome::Applied,
            succeeded,
            retained: capture.sources.len() as u64 - succeeded,
            cleared: 0,
            captured_cursor_index: capture.cursor_index,
        };
        let Some(tab) = self.find_tab_mut(capture.tab) else {
            report.outcome = ReconciliationOutcome::TabGone;
            return report;
        };
        // Both epochs, not just the adopted one: a `Rescan` that has landed
        // but which this tab has not reconciled against yet still leaves the
        // captured ids naming a superseded enumeration. The ordinary clear
        // (`Tab::sync_enumeration_epoch`) happens first, exactly as today,
        // and this adds nothing back.
        if tab.enumeration_epoch() != capture.epoch
            || tab.session().enumeration_epoch() != capture.epoch
        {
            report.outcome = ReconciliationOutcome::SupersededByEpoch;
            return report;
        }
        if tab.selection_revision() != capture.selection_revision {
            report.outcome = ReconciliationOutcome::SupersededBySelection;
            return report;
        }
        if tab.context_revision() != capture.context_revision {
            report.outcome = ReconciliationOutcome::SupersededByContext;
            return report;
        }
        let cleared_ids = proven_entries(&capture.sources, proof);
        // Snapshot the rows this copy cleared BEFORE clearing them, while
        // they are still known-fresh within this epoch (the guards above
        // just confirmed it) — `Workspace::restore_previous_selection`
        // re-verifies them later, against whatever the listing looks like at
        // restore time, not against this moment.
        let snapshot = if capture.is_copy && !cleared_ids.is_empty() {
            tab.session()
                .ids_and_rows_within_epoch(capture.epoch, &cleared_ids)
        } else {
            None
        };
        report.cleared = tab.clear_marks(&cleared_ids);
        if let Some(entries) = snapshot {
            // At most one per tab (design decision 3): this overwrites
            // whatever the tab held before.
            self.previous_selections.insert(
                capture.tab,
                PreviousSelection {
                    epoch: capture.epoch,
                    entries,
                },
            );
        }
        report
    }

    /// `select.restore_previous`: replace the active tab's marks with the
    /// surviving, verified sources of the one previous completed-copy
    /// selection it remembers (`selection-model`'s "Previous copy selection
    /// can be explicitly restored"). Touches no file and no undo history —
    /// a pure selection convenience.
    ///
    /// Refuses with [`CoreError::RestoreUnavailable`] rather than silently
    /// doing nothing when: no snapshot exists for the active tab; navigation
    /// or a rescan invalidated it (checked here by epoch, since navigation
    /// itself already drops the snapshot outright — see
    /// `Workspace::navigate_tab`); or none of its captured sources can still
    /// be verified against the current listing.
    pub fn restore_previous_selection(&mut self) -> Result<()> {
        // Sync epoch first, exactly like every other selection command
        // (`Workspace::active_tab_mut`), so a landed-but-unadopted rescan is
        // visible before the epoch comparison below rather than after it.
        let tab_id = self.active_tab_mut().id();
        let Some(snapshot) = self.previous_selections.get(&tab_id) else {
            return Err(CoreError::RestoreUnavailable(
                "no previous selection is available for this tab".to_owned(),
            ));
        };
        let epoch = snapshot.epoch;
        let captured = snapshot.entries.clone();
        let ids: Vec<EntryId> = captured.iter().map(|(id, _, _)| *id).collect();

        let tab = self.active_tab_mut();
        if tab.enumeration_epoch() != epoch {
            return Err(CoreError::RestoreUnavailable(
                "the source listing has changed since the copy completed".to_owned(),
            ));
        }
        // Same epoch-under-lock guarantee `apply_reconciliation` relies on:
        // refuses outright if a `Rescan` commits between the check above and
        // this read.
        let Some(current) = tab.session().ids_and_rows_within_epoch(epoch, &ids) else {
            return Err(CoreError::RestoreUnavailable(
                "the source listing has changed since the copy completed".to_owned(),
            ));
        };
        let current_by_id: HashMap<EntryId, (Row, u64)> = current
            .into_iter()
            .map(|(id, row, stamp)| (id, (row, stamp)))
            .collect();
        // A same-name replacement is not proof of the same object: an id that
        // still resolves within the same epoch may now name a DIFFERENT
        // object — a freed slot is recycled by the next insert, and the row
        // that lands in it can be byte-for-byte identical (same name, same
        // size, same second-granularity mtime: `cp -p`, `touch -r`, an rsync
        // `--times` restore, or simply two empty files).
        //
        // So the row is only the cheap first gate; the slot's insert stamp is
        // what decides. Anything that fails either is left unmarked — fail
        // closed, never resolved by basename alone (design decision 5).
        let verified: HashSet<EntryId> = captured
            .into_iter()
            .filter(|(id, row, stamp)| {
                current_by_id
                    .get(id)
                    .is_some_and(|(current_row, current_stamp)| {
                        current_row == row && current_stamp == stamp
                    })
            })
            .map(|(id, _, _)| id)
            .collect();
        if verified.is_empty() {
            return Err(CoreError::RestoreUnavailable(
                "none of the previously copied sources can be verified".to_owned(),
            ));
        }
        *tab.selection_mut() = verified;
        Ok(())
    }
}

/// The one previous completed-copy selection a tab remembers (design
/// decision 3). Written only by [`Workspace::apply_reconciliation`], when a
/// successful copy clears unchanged source marks; replaced by the next one;
/// dropped outright by navigation (`Workspace::navigate_tab`, including
/// `nav.refresh`) rather than left to expire on its own.
pub(super) struct PreviousSelection {
    /// The enumeration these ids and rows belong to. `EntryId`s from any
    /// other epoch are dead (see this module's docs) — a restore whose tab
    /// has since moved to a different epoch is refused outright, never
    /// resolved by name.
    epoch: u64,
    /// Each captured source's id, paired with the row it named when the copy
    /// completed and that slot's insert stamp.
    ///
    /// Both halves are re-read at restore time and both must match. The row
    /// is the cheap gate; the **stamp is what decides**, because a row proves
    /// nothing about object continuity — a replacement of equal size written
    /// at the same second-granularity mtime compares exactly equal, and the
    /// freed slot is recycled by the very next insert. See
    /// [`crate::ListingTable::slot_stamp`].
    entries: Vec<(EntryId, Row, u64)>,
}

/// Page through one terminal job's outcome rows for the destinations this
/// capture is waiting on.
///
/// Stops as soon as every captured destination is accounted for, at the end
/// of the job's rows, or at [`MAX_RECONCILED_ROWS`] — whichever comes first.
fn proven_destinations(engine: &helm_ops::Engine, capture: &CapturedOperation) -> HashSet<String> {
    let wanted: HashSet<String> = capture
        .sources
        .iter()
        .map(|source| source.destination.clone())
        .collect();
    let mut found = HashSet::new();
    let mut offset = 0u64;
    while found.len() < wanted.len() && offset < MAX_RECONCILED_ROWS {
        let Some(window) = engine.file_outcomes(capture.job, offset, MAX_FILE_OUTCOME_WINDOW)
        else {
            break;
        };
        if window.rows.is_empty() {
            break;
        }
        collect_proven(&window.rows, &wanted, &mut found);
        offset = offset.saturating_add(window.rows.len() as u64);
        if offset >= window.total {
            break;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use helm_ops::{FileOutcomeResult, FileOutcomeRow, WorkTotal};
    use helm_testkit::FakeVfs;

    /// Real ids from a real table — [`EntryId`] is deliberately not
    /// constructible from anywhere but the listing that minted it.
    fn ids(count: usize) -> Vec<EntryId> {
        let mut builder = FakeVfs::builder().dir("/ids");
        for n in 0..count {
            builder = builder.file(&format!("/ids/e{n}.txt"), 1);
        }
        let table = crate::ListingTable::enumerate(&builder.build(), &vpath("/ids"))
            .expect("the fixture listing must enumerate");
        (0..count)
            .map(|at| table.id_at(at).expect("one id per fixture entry"))
            .collect()
    }

    fn vpath(path: &str) -> helm_vfs::VPath {
        helm_vfs::VPath::parse(path).expect("valid test path")
    }

    fn wanted(paths: &[&str]) -> HashSet<String> {
        paths.iter().map(|path| (*path).to_owned()).collect()
    }

    fn settled(path: &str, result: FileOutcomeResult) -> FileOutcomeRow {
        FileOutcomeRow::Settled {
            path: path.to_owned(),
            result,
            transferred: WorkTotal::Unknown,
            total: WorkTotal::Unknown,
        }
    }

    fn pending(path: &str) -> FileOutcomeRow {
        FileOutcomeRow::Pending {
            path: path.to_owned(),
            total: WorkTotal::Unknown,
        }
    }

    fn captured(entry: EntryId, destination: &str) -> CapturedSource {
        CapturedSource {
            entry,
            destination: destination.to_owned(),
        }
    }

    /// The whole rule in one assertion: an explicit `Succeeded` row is the
    /// only shape that proves anything. Every other row shape — and the
    /// absence of a row — leaves its source marked.
    #[test]
    fn only_an_explicit_succeeded_row_counts_as_proof() {
        let good = "/dst/good.txt";
        let bad = "/dst/bad.txt";
        let skipped = "/dst/skipped.txt";
        let waiting = "/dst/waiting.txt";
        let gone = "/dst/gone.txt";
        let asked = wanted(&[good, bad, skipped, waiting, gone]);
        let rows = vec![
            settled(good, FileOutcomeResult::Succeeded),
            settled(bad, FileOutcomeResult::Failed),
            settled(skipped, FileOutcomeResult::Skipped),
            pending(waiting),
            // An evicted row names nothing at all — which is exactly why a
            // capture can never read success out of one.
            FileOutcomeRow::Expired,
        ];

        let mut found = HashSet::new();
        collect_proven(&rows, &asked, &mut found);

        assert_eq!(found, wanted(&[good]));
    }

    /// An expired row is the retention limit talking, not an outcome. The
    /// source it would have named keeps its mark.
    #[test]
    fn an_expired_row_proves_nothing_about_the_source_it_would_have_named() {
        let destination = "/dst/evicted.txt";
        let sources = vec![captured(ids(1)[0], destination)];
        let asked = wanted(&[destination]);

        let mut found = HashSet::new();
        collect_proven(&[FileOutcomeRow::Expired], &asked, &mut found);

        assert!(found.is_empty());
        assert!(
            proven_entries(&sources, &Proof::Rows(found)).is_empty(),
            "an expired row must leave its source marked"
        );
    }

    /// The blocker's proof path, at unit level: a source the per-row
    /// evidence can never reach — a directory, whose plan items are all
    /// directory-shaped and so emit no row at all — is still covered when the
    /// job itself finished provably clean.
    #[test]
    fn the_whole_job_proof_covers_a_source_with_no_row_of_its_own() {
        let destination = "/dst/photos";
        let sources = vec![captured(ids(1)[0], destination)];

        // The row evidence is empty: this is exactly the directory case.
        let mut found = HashSet::new();
        collect_proven(&[], &wanted(&[destination]), &mut found);
        assert!(
            proven_entries(&sources, &Proof::Rows(found)).is_empty(),
            "per-row evidence cannot reach a directory — that is the whole problem"
        );

        assert_eq!(
            proven_entries(&sources, &Proof::WholeJob),
            vec![sources[0].entry],
            "a provably clean job proves every source it carried"
        );
    }

    /// The cancelled case: the job stopped before it ever reached this item,
    /// so there is no row of any shape.
    #[test]
    fn a_source_with_no_row_at_all_keeps_its_mark() {
        let destination = "/dst/never-reached.txt";
        let sources = vec![captured(ids(1)[0], destination)];

        let mut found = HashSet::new();
        collect_proven(&[], &wanted(&[destination]), &mut found);

        assert!(proven_entries(&sources, &Proof::Rows(found)).is_empty());
    }

    /// Bounded storage: paging a huge job's outcomes must not grow the proven
    /// set past the capture that asked for it.
    #[test]
    fn a_succeeded_row_this_capture_never_asked_about_is_not_retained() {
        let mine = "/dst/mine.txt";
        let theirs = "/dst/someone-elses.txt";

        let mut found = HashSet::new();
        collect_proven(
            &[
                settled(mine, FileOutcomeResult::Succeeded),
                settled(theirs, FileOutcomeResult::Succeeded),
            ],
            &wanted(&[mine]),
            &mut found,
        );

        assert_eq!(found, wanted(&[mine]));
    }

    /// The load-bearing case. Outcome rows carry the destination, so a
    /// capture whose destination basename differs from its source basename is
    /// resolvable only through the pairing the capture itself recorded.
    #[test]
    fn pairing_is_by_captured_destination_not_by_source_name() {
        let entry = ids(1)[0];
        let destination = "/left/renamed.txt";
        let sources = vec![captured(entry, destination)];

        let mut found = HashSet::new();
        collect_proven(
            &[settled(destination, FileOutcomeResult::Succeeded)],
            &wanted(&[destination]),
            &mut found,
        );
        assert_eq!(
            proven_entries(&sources, &Proof::Rows(found)),
            vec![entry],
            "the captured destination is what a row can be matched against"
        );

        // The same job, matched the way it cannot be: by the source's own
        // name, which no outcome row ever carries.
        let mut by_source_name = HashSet::new();
        collect_proven(
            &[settled("/left/old.txt", FileOutcomeResult::Succeeded)],
            &wanted(&[destination]),
            &mut by_source_name,
        );
        assert!(
            proven_entries(&sources, &Proof::Rows(by_source_name)).is_empty(),
            "a row naming the source path is not proof about the destination"
        );
    }
}

#[cfg(test)]
mod tab_lifetime_tests {
    use super::*;
    use helm_testkit::FakeVfs;
    use std::sync::Arc;

    fn vpath(path: &str) -> VPath {
        VPath::parse(path).expect("valid test path")
    }

    /// A workspace over a two-directory fake tree, with a second tab already
    /// open on the left so one can be closed without hitting the
    /// never-empty-column invariant.
    fn workspace_with_two_left_tabs() -> Workspace {
        let vfs = FakeVfs::builder()
            .dir("/left")
            .file("/left/a.txt", 1)
            .dir("/right")
            .build();
        let mut mounts = helm_vfs::MountTable::new();
        mounts.mount(VPath::from_segments(Vec::new()), Arc::new(vfs));
        let mut ws = Workspace::new(mounts, vpath("/left"), vpath("/right"))
            .expect("the fixture workspace must open");
        ws.new_tab(PaneSide::Left)
            .expect("a second left tab must open");
        ws
    }

    /// Fix round 1, finding 5: `previous_selections` documents itself as
    /// bounded by the number of open tabs, but `TabId`s are never reused — so
    /// a snapshot left behind by a closed tab would be retained for the
    /// workspace's lifetime and never be reachable again.
    ///
    /// White-box on purpose: this is a retention guarantee, not user-visible
    /// behaviour — a closed tab's snapshot has no query that could observe it.
    #[test]
    fn closing_a_tab_drops_its_previous_selection_snapshot() {
        let mut ws = workspace_with_two_left_tabs();
        let doomed = ws.column(PaneSide::Left).active().id();
        ws.previous_selections.insert(
            doomed,
            PreviousSelection {
                epoch: ws
                    .column(PaneSide::Left)
                    .active()
                    .session()
                    .enumeration_epoch(),
                entries: Vec::new(),
            },
        );

        ws.close_tab_by_id(doomed).expect("the tab must close");

        assert!(
            !ws.previous_selections.contains_key(&doomed),
            "a closed tab's snapshot is unreachable forever — it must not be retained"
        );
    }

    /// The same guarantee through `tab.close_others`, which closes tabs
    /// without going through `close_tab`.
    #[test]
    fn closing_other_tabs_drops_their_previous_selection_snapshots() {
        let mut ws = workspace_with_two_left_tabs();
        let epoch = ws
            .column(PaneSide::Left)
            .active()
            .session()
            .enumeration_epoch();
        let kept = ws.column(PaneSide::Left).active().id();
        let doomed: Vec<_> = ws
            .column(PaneSide::Left)
            .tabs()
            .iter()
            .map(|tab| tab.id())
            .filter(|id| *id != kept)
            .collect();
        assert!(
            !doomed.is_empty(),
            "the fixture must have a tab to close besides the active one"
        );
        for id in ws
            .column(PaneSide::Left)
            .tabs()
            .iter()
            .map(|tab| tab.id())
            .collect::<Vec<_>>()
        {
            ws.previous_selections.insert(
                id,
                PreviousSelection {
                    epoch,
                    entries: Vec::new(),
                },
            );
        }

        ws.close_other_tabs().expect("close_others must succeed");

        for id in &doomed {
            assert!(
                !ws.previous_selections.contains_key(id),
                "every closed tab's snapshot must go with it"
            );
        }
        assert!(
            ws.previous_selections.contains_key(&kept),
            "the surviving tab keeps its own snapshot"
        );
    }
}
