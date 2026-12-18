//! Engine side of the bounded undo stack: arming finished jobs, the step and
//! byte limits, eviction with backup cleanup, and the stack summary.
//!
//! Every stack change is journaled before it is applied in memory. Evicted
//! entries are written first ([`Journal::record_undo_evicted`] makes their
//! job's backups a durable cleanup obligation), then those backups are
//! discarded. A barrier keeps its own job's backups until it is evicted; the
//! size-limit barrier releases them at once, since keeping them defeats the cap.
//! Barrier backups count 0 toward the byte budget: `UndoUnavailable` records
//! no size, so a reopened stack could not count them either.
//!
//! Each finished job is armed once (`claim_arming` in the engine), so an
//! older job that finishes late is inserted beneath newer entries and then
//! limited like any other: if it is the oldest beyond the cap it is evicted at
//! once, its backups with it.

use std::sync::Arc;

use helm_api::JobId;
use helm_vfs::{FileType, VPath, VfsProvider};

use super::{
    attempt_pending_backup_cleanup, journal_write, lock, retire_replacement_backup,
    EngineUndoDescriptor, EngineUndoEntry, Shared, UndoCandidate,
};
use crate::error::Result;
use crate::hashing::Sha256Hasher;
use crate::journal::{Journal, RecoveredUndo};
use crate::runner::BackupCheckpoint;
use crate::undo_stack::{
    receipt_backups, StackEntry, UndoLimits, UndoStack, UNDO_BACKUP_LIMIT_REASON,
};
use crate::{
    BackupOwnership, EffectPath, PreservedTargetGuard, RelocationIdentity, UndoEffect, UndoOrigin,
    UndoReceipt, UndoUnavailable,
};

const UNDURABLE_REASON: &str = "the undo slot could not be made durable";
const MANAGED_BURIED_REASON: &str =
    "Managed folder cleanup can be undone only as the latest step; apply or restore it again from Managed Folders";

/// Push a finished job's entry beneath any later submission, then evict
/// from the bottom until the stack fits its limits.
pub(super) fn arm(shared: &Arc<Shared>, candidate: UndoCandidate) {
    let (released, durable) = {
        let mut stack = lock(&shared.undo_stack);
        let limits = *lock(&shared.undo_limits);
        let (entry, mut released) = candidate_entry(shared, candidate, limits);
        let releasing = !released.is_empty();
        if journal_write(shared, |journal| record_entry(journal, &entry, releasing)).is_err() {
            stack.insert(undurable(&entry));
            (released, false)
        } else {
            // Only the old top and the new entry can be newly buried.
            let below = stack.entries().last().map(StackEntry::key);
            let pushed = entry.key();
            stack.insert(entry);
            for key in below.into_iter().chain([pushed]) {
                bury_managed(shared, &mut stack, key);
            }
            let _ = evict_over_limits(shared, &mut stack, limits, &mut released);
            (released, true)
        }
    };
    if durable {
        release(shared, released);
    } else {
        // No durable barrier names them: schedule each on its own record.
        released
            .into_iter()
            .for_each(|ownership| retire_replacement_backup(shared, ownership));
    }
}

/// Replace the limits and evict whatever no longer fits on either stack, now.
pub(super) fn set_limits(shared: &Arc<Shared>, limits: UndoLimits) -> Result<()> {
    let mut released = Vec::new();
    let evicted = {
        let mut stack = lock(&shared.undo_stack);
        *lock(&shared.undo_limits) = limits;
        evict_over_limits(shared, &mut stack, limits, &mut released)
    };
    release(shared, released);
    evicted?;
    super::engine_redo::evict_over_limits(shared, &mut lock(&shared.redo_stack), limits)
}

/// Stack entries newest first, as frontends list them.
pub(super) fn summary(stack: &UndoStack) -> Vec<EngineUndoEntry> {
    stack
        .entries()
        .iter()
        .rev()
        .filter_map(|entry| match entry.state() {
            RecoveredUndo::Ready(receipt) | RecoveredUndo::Consuming { receipt, .. } => {
                Some(EngineUndoEntry::Ready(EngineUndoDescriptor {
                    source_job_id: receipt.source_job_id(),
                    origin: receipt.origin(),
                    submission_sequence: receipt.submission_sequence(),
                }))
            }
            RecoveredUndo::Unavailable(descriptor) => {
                Some(EngineUndoEntry::Unavailable(descriptor.clone()))
            }
            RecoveredUndo::Empty | RecoveredUndo::Spent(_) => None,
        })
        .collect()
}

/// A managed step is undoable only as the newest entry: once newer work is
/// armed above it, the ready entry `key` becomes a barrier in place. The
/// journal records it as a barrier for an already live sequence, which only
/// the stack format (15) replays in place; its backups stay until eviction.
/// A refused write leaves it ready, which keeps its managed receipt.
fn bury_managed(shared: &Arc<Shared>, stack: &mut UndoStack, key: (u64, u64)) {
    let entries = stack.entries();
    if entries.last().map(StackEntry::key) == Some(key) {
        return;
    }
    let Some(receipt) = entries
        .iter()
        .find(|entry| entry.key() == key && matches!(entry.state(), RecoveredUndo::Ready(_)))
        .and_then(StackEntry::receipt)
    else {
        return;
    };
    if !is_managed(shared, receipt) {
        return;
    }
    let entry = barrier(receipt, MANAGED_BURIED_REASON);
    if journal_write(shared, |journal| record_entry(journal, &entry, false)).is_ok() {
        stack.insert(entry);
    }
}

/// Whether `receipt`'s job holds the managed proof of its relocation.
// ponytail: checks the first relocation only, since a managed job relocates
// nothing but managed folders; this keeps a large rename to one lookup.
pub(super) fn is_managed(shared: &Shared, receipt: &UndoReceipt) -> bool {
    let Some((from, to)) = receipt.effects().iter().find_map(|effect| match effect {
        UndoEffect::Relocated { from, to, .. } => Some((from, to)),
        _ => None,
    }) else {
        return false;
    };
    lock(&shared.journal)
        .as_ref()
        .and_then(Journal::managed_proofs)
        .is_some_and(|proofs| proofs.proves_job(receipt.source_job_id(), from.path(), to.path()))
}

/// Whether any entry still needs the relocation `from` ↔ `to`, or an undo
/// is being committed. A relocation stays live while any ready entry names it.
pub(super) fn holds_relocation(stack: &UndoStack, from: &VPath, to: &VPath) -> bool {
    stack.entries().iter().any(|entry| {
        matches!(entry.state(), RecoveredUndo::Consuming { .. })
            || entry
                .receipt()
                .is_some_and(|receipt| receipt.effects().iter().any(|e| relocates(e, from, to)))
    })
}

fn relocates(effect: &UndoEffect, from: &VPath, to: &VPath) -> bool {
    let UndoEffect::Relocated { from: a, to: b, .. } = effect else {
        return false;
    };
    (a.path() == from && b.path() == to) || (a.path() == to && b.path() == from)
}

/// Measure the entry an overwrite backup is about to keep, at its `Owned`
/// checkpoint, and remember it for the receipt's byte accounting.
pub(super) fn measure_backup(
    shared: &Shared,
    state: BackupCheckpoint,
    ownership: &BackupOwnership,
) -> Option<u64> {
    if state != BackupCheckpoint::Owned {
        return None;
    }
    let bytes = shared
        .provider
        .metadata_no_follow(ownership.destination().path())
        .ok()?
        .size;
    lock(&shared.backup_bytes).insert(
        (ownership.source_job_id().get(), ownership.item_index()),
        bytes,
    );
    Some(bytes)
}

/// The entry a finished job pushes, and the backups the size-limit barrier
/// releases.
fn candidate_entry(
    shared: &Arc<Shared>,
    candidate: UndoCandidate,
    limits: UndoLimits,
) -> (StackEntry, Vec<BackupOwnership>) {
    let reason = barrier_reason(candidate.origin, &candidate.facts.unavailable_reasons);
    let receipt = UndoReceipt::new(
        candidate.source_job_id,
        candidate.origin,
        candidate.submission_sequence,
        candidate.facts.effects,
    )
    .with_preserved_targets(candidate.facts.preserved_targets);
    let bytes = receipt_bytes(shared, &receipt);
    if let Some(reason) = reason {
        return (barrier(&receipt, reason), Vec::new());
    }
    if bytes > limits.max_backup_bytes() {
        let owned = job_backups(shared, receipt.source_job_id());
        return (barrier(&receipt, UNDO_BACKUP_LIMIT_REASON), owned);
    }
    (StackEntry::ready(receipt, bytes), Vec::new())
}

fn barrier(receipt: &UndoReceipt, reason: impl Into<String>) -> StackEntry {
    StackEntry::barrier(UndoUnavailable::new(
        receipt.source_job_id(),
        receipt.origin(),
        receipt.submission_sequence(),
        reason,
    ))
}

fn barrier_reason(origin: UndoOrigin, reasons: &[String]) -> Option<String> {
    let first = reasons.first()?;
    Some(match origin {
        UndoOrigin::TrashRestore => crate::TRASH_RESTORE_UNDO_BARRIER_REASON.to_owned(),
        UndoOrigin::TrashPurge => crate::TRASH_PURGE_UNDO_BARRIER_REASON.to_owned(),
        _ => first.clone(),
    })
}

/// Bytes the receipt's overwrite backups hold; unmeasured backups count 0.
/// The job's measurements are no longer needed once its entry is built.
fn receipt_bytes(shared: &Shared, receipt: &UndoReceipt) -> u64 {
    let mut measured = lock(&shared.backup_bytes);
    let bytes = receipt_backups(receipt)
        .filter_map(|backup| {
            measured
                .get(&(backup.source_job_id().get(), backup.item_index()))
                .copied()
        })
        .fold(0u64, u64::saturating_add);
    let job = receipt.source_job_id().get();
    measured.retain(|(source, _), _| *source != job);
    bytes
}

fn record_entry(journal: &mut Journal, entry: &StackEntry, releasing: bool) -> Result<()> {
    match entry.state() {
        RecoveredUndo::Ready(receipt) => {
            journal.record_undo_ready_sized(receipt, entry.backup_bytes())
        }
        RecoveredUndo::Unavailable(descriptor) if releasing => {
            journal.record_undo_releasing_barrier(descriptor)
        }
        RecoveredUndo::Unavailable(descriptor) => journal.record_undo_unavailable(descriptor),
        _ => Ok(()),
    }
}

/// In-memory barrier for an entry the journal refused: nothing older may be
/// undone past this job, and its receipt is not offered.
fn undurable(entry: &StackEntry) -> StackEntry {
    match entry.state() {
        RecoveredUndo::Ready(receipt) => barrier(receipt, UNDURABLE_REASON),
        _ => entry.clone(),
    }
}

/// Durably evict bottom entries beyond `limits`, collecting their backups.
fn evict_over_limits(
    shared: &Arc<Shared>,
    stack: &mut UndoStack,
    limits: UndoLimits,
    released: &mut Vec<BackupOwnership>,
) -> Result<()> {
    for (source, sequence) in stack.over_limits(limits) {
        journal_write(shared, |journal| {
            journal.record_undo_evicted(JobId::new(source), sequence)
        })?;
        if stack.evict(source, sequence).is_some() {
            released.extend(job_backups(shared, JobId::new(source)));
        }
    }
    Ok(())
}

/// Every backup the journal still owns for `job`, ready entry or barrier.
fn job_backups(shared: &Shared, job: JobId) -> Vec<BackupOwnership> {
    lock(&shared.known_backups)
        .iter()
        .filter(|backup| backup.ownership.source_job_id() == job)
        .map(|backup| backup.ownership.clone())
        .collect()
}

/// Discard backups the journal already owes cleanup (an eviction or the
/// size-limit barrier says so on replay). A refused discard stays pending and
/// is reported by `attempt_pending_backup_cleanup` itself.
fn release(shared: &Arc<Shared>, released: Vec<BackupOwnership>) {
    for ownership in released {
        {
            let mut pending = lock(&shared.pending_backup_cleanups);
            if !pending.contains(&ownership) {
                pending.push(ownership.clone());
            }
        }
        let _ = attempt_pending_backup_cleanup(shared, &ownership);
    }
}

fn path_covers(root: &VPath, candidate: &VPath) -> bool {
    let root_segs = root.segments();
    let cand_segs = candidate.segments();
    cand_segs.len() >= root_segs.len() && cand_segs[..root_segs.len()] == *root_segs
}

fn hash_optional_bool(hasher: &mut Sha256Hasher, value: Option<bool>) {
    let tag: u8 = match value {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    };
    hasher.update(&[tag]);
}

/// Compute a strong digest of a non-directory entry's content and stable
/// metadata (everything except OS `ctime`/`ChangeTime`).
fn compute_preserved_digest(provider: &dyn VfsProvider, path: &VPath) -> Option<[u8; 32]> {
    let before = provider.metadata_no_follow(path).ok()?;
    let mut hasher = Sha256Hasher::new();
    hasher.update(b"helm-ops-preserved-target-v1\0");
    match before.file_type {
        FileType::Dir => None,
        FileType::File => {
            hasher.update(b"file\0");
            hasher.update(&before.size.to_le_bytes());
            match before.mtime {
                Some(secs) => {
                    hasher.update(&[1]);
                    hasher.update(&secs.to_le_bytes());
                }
                None => hasher.update(&[0]),
            }
            hasher.update(&[u8::from(before.is_hidden)]);
            hash_optional_bool(&mut hasher, before.attributes.readonly);
            hash_optional_bool(&mut hasher, before.attributes.system);
            hash_optional_bool(&mut hasher, before.attributes.executable);
            let posix = before
                .extras
                .as_ref()
                .and_then(|e| e.posix_mode)
                .unwrap_or(0);
            hasher.update(&posix.to_le_bytes());

            let mut reader = provider.read(path).ok()?;
            let mut buf = [0_u8; 64 * 1024];
            let mut total = 0_u64;
            loop {
                let n = reader.read(&mut buf).ok()?;
                if n == 0 {
                    break;
                }
                total = total.saturating_add(n as u64);
                hasher.update(&buf[..n]);
            }
            drop(reader);
            let after = provider.metadata_no_follow(path).ok()?;
            if total != before.size
                || after.file_type != before.file_type
                || after.size != before.size
                || after.mtime != before.mtime
                || after.is_hidden != before.is_hidden
                || after.attributes != before.attributes
            {
                return None;
            }
            Some(hasher.finalize())
        }
        FileType::Symlink { .. } => {
            // Do not read symlinks directly off the host OS; helm-ops stays
            // VfsProvider-only. Symlinks fail closed to normal proof checks.
            None
        }
    }
}

/// Before a `Trash` or `Relocate` (`Rename`/`Move`) mutates `touched_paths`,
/// inspect ready entries on the undo stack for any `Created` or `Replaced`
/// file/symlink under those paths whose proof still matches right now.
///
/// Zero I/O when nothing in the bounded undo stack overlaps `touched_paths`.
pub(super) fn capture_preserved_guards_for_paths(
    shared: &Shared,
    touched_paths: &[VPath],
) -> Vec<PreservedTargetGuard> {
    if touched_paths.is_empty() {
        return Vec::new();
    }
    let mut candidates: Vec<(EffectPath, helm_vfs::MutationProof)> = Vec::new();
    {
        let stack = lock(&shared.undo_stack);
        for entry in stack.entries() {
            let Some(receipt) = entry.receipt() else {
                continue;
            };
            for effect in receipt.effects() {
                let (target, proof) = match effect {
                    UndoEffect::Created { target, proof }
                    | UndoEffect::Replaced { target, proof, .. }
                    | UndoEffect::MovedCrossVolume {
                        to: target, proof, ..
                    } => (target, *proof),
                    _ => continue,
                };
                if touched_paths
                    .iter()
                    .any(|root| path_covers(root, target.path()))
                    && !candidates
                        .iter()
                        .any(|(seen, seen_proof)| seen == target && *seen_proof == proof)
                {
                    candidates.push((target.clone(), proof));
                }
            }
        }
    }
    if candidates.is_empty() {
        return Vec::new();
    }

    let mut guards = Vec::new();
    for (target, prior_proof) in candidates {
        if shared
            .provider
            .mutation_proof_matches(target.path(), &prior_proof)
            != Ok(true)
        {
            continue;
        }
        let Some(content_digest) = compute_preserved_digest(&*shared.provider, target.path())
        else {
            continue;
        };
        let relocation_identity = shared
            .provider
            .capture_relocation_identity(target.path())
            .ok()
            .and_then(|token| RelocationIdentity::new(token).ok());
        guards.push(PreservedTargetGuard {
            target,
            prior_proof,
            content_digest,
            relocation_identity,
        });
    }
    guards
}

/// After an Undo job cleanly restores or relocates entries back to their
/// original paths, refresh any older ready `Created`/`Replaced` receipt proofs
/// whose pre-mutation guard still matches byte-for-byte.
pub(super) fn refresh_preserved_targets_after_undo(shared: &Arc<Shared>, undone: &UndoReceipt) {
    if undone.preserved_targets().is_empty() {
        return;
    }
    let mut updates: Vec<(EffectPath, helm_vfs::MutationProof, helm_vfs::MutationProof)> =
        Vec::new();
    for guard in undone.preserved_targets() {
        if compute_preserved_digest(&*shared.provider, guard.target.path())
            != Some(guard.content_digest)
        {
            continue;
        }
        if undone.origin() != UndoOrigin::Trash {
            if let Some(ref expected_id) = guard.relocation_identity {
                if shared
                    .provider
                    .inspect_relocation_identity(guard.target.path(), expected_id.as_str())
                    .ok()
                    .as_deref()
                    != Some(expected_id.as_str())
                {
                    continue;
                }
            }
        }
        let Ok(fresh_proof) = shared.provider.capture_mutation_proof(guard.target.path()) else {
            continue;
        };
        if fresh_proof != guard.prior_proof {
            updates.push((guard.target.clone(), guard.prior_proof, fresh_proof));
        }
    }
    if updates.is_empty() {
        return;
    }

    let mut refreshed_entries: Vec<(UndoReceipt, u64)> = Vec::new();
    {
        let stack = lock(&shared.undo_stack);
        for entry in stack.entries() {
            let RecoveredUndo::Ready(receipt) = entry.state() else {
                continue;
            };
            let mut updated = receipt.clone();
            let mut changed = false;
            for (target, prior_proof, fresh_proof) in &updates {
                changed |= updated.replace_target_proof(target, prior_proof, *fresh_proof);
            }
            if changed {
                refreshed_entries.push((updated, entry.backup_bytes()));
            }
        }
    }

    for (updated, backup_bytes) in refreshed_entries {
        if journal_write(shared, |journal| {
            journal.record_undo_ready_sized(&updated, backup_bytes)
        })
        .is_ok()
        {
            lock(&shared.undo_stack).insert(StackEntry::ready(updated, backup_bytes));
        }
    }
}
