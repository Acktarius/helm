//! The bounded, workspace-global undo stack: ordering, limits and eviction choice.
//!
//! Pure data shared by journal replay and the engine. It never touches the
//! journal or a provider; callers make every change durable first.

use std::num::NonZeroUsize;

use helm_api::JobId;

use crate::journal::RecoveredUndo;
use crate::undo::{BackupOwnership, UndoEffect, UndoReceipt, UndoUnavailable};

/// Barrier reason when one job's overwrite backups exceed the undo byte budget.
pub const UNDO_BACKUP_LIMIT_REASON: &str =
    "Undo is unavailable: the replaced files are larger than the undo backup limit";

/// Bounds on the undo stack: entry count and journal-owned backup bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UndoLimits {
    max_steps: NonZeroUsize,
    max_backup_bytes: u64,
}

impl UndoLimits {
    /// 20 steps and 512 MiB of overwrite backups.
    pub const DEFAULT: Self = Self {
        max_steps: match NonZeroUsize::new(20) {
            Some(steps) => steps,
            None => NonZeroUsize::MIN,
        },
        max_backup_bytes: 512 * 1024 * 1024,
    };

    pub const fn new(max_steps: NonZeroUsize, max_backup_bytes: u64) -> Self {
        Self {
            max_steps,
            max_backup_bytes,
        }
    }

    pub const fn max_steps(self) -> NonZeroUsize {
        self.max_steps
    }

    pub const fn max_backup_bytes(self) -> u64 {
        self.max_backup_bytes
    }
}

impl Default for UndoLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// One live stack entry: a ready receipt, a barrier, or a receipt being consumed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StackEntry {
    state: RecoveredUndo,
    /// Bytes held by this entry's journal-owned overwrite backups. Receipts
    /// recorded before sizes were journaled count as 0.
    backup_bytes: u64,
}

impl StackEntry {
    pub(crate) fn ready(receipt: UndoReceipt, backup_bytes: u64) -> Self {
        Self {
            state: RecoveredUndo::Ready(receipt),
            backup_bytes,
        }
    }

    pub(crate) fn barrier(descriptor: UndoUnavailable) -> Self {
        Self {
            state: RecoveredUndo::Unavailable(descriptor),
            backup_bytes: 0,
        }
    }

    pub(crate) fn state(&self) -> &RecoveredUndo {
        &self.state
    }

    pub(crate) fn backup_bytes(&self) -> u64 {
        self.backup_bytes
    }

    /// `(source job, submission sequence)` naming this entry in the journal.
    pub(crate) fn key(&self) -> (u64, u64) {
        match &self.state {
            RecoveredUndo::Ready(receipt)
            | RecoveredUndo::Spent(receipt)
            | RecoveredUndo::Consuming { receipt, .. } => {
                (receipt.source_job_id().get(), receipt.submission_sequence())
            }
            RecoveredUndo::Unavailable(descriptor) => (
                descriptor.source_job_id().get(),
                descriptor.submission_sequence(),
            ),
            RecoveredUndo::Empty => (0, 0),
        }
    }

    fn sequence(&self) -> u64 {
        self.key().1
    }

    /// The receipt of a ready or consuming entry.
    pub(crate) fn receipt(&self) -> Option<&UndoReceipt> {
        match &self.state {
            RecoveredUndo::Ready(receipt) | RecoveredUndo::Consuming { receipt, .. } => {
                Some(receipt)
            }
            _ => None,
        }
    }
}

/// Exact overwrite backups a receipt's inverse would restore.
pub(crate) fn receipt_backups(receipt: &UndoReceipt) -> impl Iterator<Item = &BackupOwnership> {
    receipt.effects().iter().filter_map(|effect| match effect {
        UndoEffect::Replaced { backup, .. } => Some(backup),
        UndoEffect::MovedCrossVolume {
            backup: Some(backup),
            ..
        } => Some(backup),
        _ => None,
    })
}

/// Undo entries ordered by source submission sequence; the top is the last.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct UndoStack {
    entries: Vec<StackEntry>,
    /// Receipt most recently consumed by an undo, reported when nothing is left.
    spent: Option<UndoReceipt>,
    /// No entry at or below this sequence may enter the stack again.
    retired: Option<u64>,
}

impl UndoStack {
    /// Entries from the bottom (oldest) to the top (newest).
    pub(crate) fn entries(&self) -> &[StackEntry] {
        &self.entries
    }

    /// The top entry, or what the last undo spent when the stack is empty.
    pub(crate) fn top(&self) -> RecoveredUndo {
        match (self.entries.last(), &self.spent) {
            (Some(entry), _) => entry.state.clone(),
            (None, Some(spent)) => RecoveredUndo::Spent(spent.clone()),
            (None, None) => RecoveredUndo::Empty,
        }
    }

    pub(crate) fn spent(&self) -> Option<&UndoReceipt> {
        self.spent.as_ref()
    }

    pub(crate) fn retired(&self) -> Option<u64> {
        self.retired
    }

    /// Whether `sequence` is on the stack or can never be pushed again.
    pub(crate) fn knows(&self, sequence: u64) -> bool {
        self.retired.is_some_and(|retired| sequence <= retired)
            || self
                .entries
                .iter()
                .any(|entry| entry.sequence() == sequence)
    }

    /// Insert beneath every later submission; replaces an entry of the same sequence.
    pub(crate) fn insert(&mut self, entry: StackEntry) {
        let sequence = entry.sequence();
        self.entries
            .retain(|current| current.sequence() != sequence);
        let at = self
            .entries
            .partition_point(|current| current.sequence() < sequence);
        self.entries.insert(at, entry);
    }

    /// Drop every entry for good; none of them can be pushed again.
    pub(crate) fn clear(&mut self) {
        if let Some(newest) = self.entries.last().map(StackEntry::sequence) {
            self.retire(newest);
        }
        self.entries.clear();
        self.spent = None;
    }

    /// Legacy single-slot replacement: forget everything, then hold `entry`.
    pub(crate) fn replace_with(&mut self, entry: Option<StackEntry>) {
        self.entries.clear();
        self.spent = None;
        self.entries.extend(entry);
    }

    /// Mark the exact ready entry as being consumed by `reverse_job`.
    pub(crate) fn mark_consuming(
        &mut self,
        source: u64,
        sequence: u64,
        reverse_job: JobId,
    ) -> bool {
        let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.key() == (source, sequence))
        else {
            return false;
        };
        let RecoveredUndo::Ready(receipt) = &entry.state else {
            return false;
        };
        entry.state = RecoveredUndo::Consuming {
            receipt: receipt.clone(),
            reverse_job,
        };
        true
    }

    /// The entry currently being consumed, if any.
    pub(crate) fn consuming(&self) -> Option<(UndoReceipt, JobId)> {
        self.entries.iter().find_map(|entry| match &entry.state {
            RecoveredUndo::Consuming {
                receipt,
                reverse_job,
            } => Some((receipt.clone(), *reverse_job)),
            _ => None,
        })
    }

    /// Durably consumed: remove the exact ready or consuming entry.
    pub(crate) fn spend(&mut self, source: u64, sequence: u64) -> bool {
        self.retire(sequence);
        let Some(at) = self.position(source, sequence) else {
            return false;
        };
        let Some(receipt) = self.entries.get(at).and_then(StackEntry::receipt).cloned() else {
            return false;
        };
        self.entries.remove(at);
        self.spent = Some(receipt);
        true
    }

    /// Remove the exact entry for good, whatever its state.
    pub(crate) fn evict(&mut self, source: u64, sequence: u64) -> Option<StackEntry> {
        self.retire(sequence);
        self.position(source, sequence)
            .map(|at| self.entries.remove(at))
    }

    /// Raise the frontier below which nothing can be pushed again.
    pub(crate) fn retire(&mut self, sequence: u64) {
        self.retired = Some(
            self.retired
                .map_or(sequence, |current| current.max(sequence)),
        );
    }

    /// Bottom entries that must go so the rest fit `limits`, oldest first.
    /// An entry being consumed is never chosen.
    pub(crate) fn over_limits(&self, limits: UndoLimits) -> Vec<(u64, u64)> {
        let mut count = self.entries.len();
        let mut bytes: u64 = self.entries.iter().map(StackEntry::backup_bytes).sum();
        let mut evicted = Vec::new();
        for entry in &self.entries {
            if count <= limits.max_steps().get() && bytes <= limits.max_backup_bytes() {
                break;
            }
            if matches!(entry.state, RecoveredUndo::Consuming { .. }) {
                break;
            }
            count -= 1;
            bytes = bytes.saturating_sub(entry.backup_bytes);
            evicted.push(entry.key());
        }
        evicted
    }

    fn position(&self, source: u64, sequence: u64) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.key() == (source, sequence))
    }
}
