## Context

See `proposal.md` — Why and `docs/roadmap.md` R1. ADR-0084 intentionally started with one durable global undo slot to prove the safety model, journal recovery, and Windows NTFS / Linux inode proofs (ADR-0150) before introducing multi-step retention and redo complexity. The [archived conflict and Undo change](../archive/2026-12-02-conflicts-undo-and-folder-loading/proposal.md) established the Windows Undo explanations. Multi-step Undo retains those explanations and their proof requirements.

## Goals / Non-Goals

**Goals:**
- Provide multi-step `Ctrl+Z` undo and `Ctrl+Y` / `Ctrl+Shift+Z` redo without weakening a single identity proof, staleness check, or irreversible-barrier rule.
- Enforce strict bounded storage for journal-owned overwrite backups (`ops.undo_backup_max_mb`) so multi-step undo can never silently fill a user's disk.
- Migrate existing single-slot journals cleanly on upgrade without losing the current undo slot.

**Non-Goals:**
- Selective out-of-order undo (cherry-picking step #3 while keeping steps #1 and #2) — file operations have causal path dependencies, so strictly LIFO stack order is required for soundness.
- Weakening Windows/Linux proof requirements or guessing identity from filename/mtime.
- Storing unlimited overwrite backups for multi-GB replaced files (an overwrite whose backup exceeds `ops.undo_backup_max_mb` records an explicit barrier instead of exhausting disk).

## Decisions

1. **Strict LIFO Undo stack + Redo stack cleared on any new mutation.**
   - *Rationale:* File operations form a causal chain (`mkdir A` → `copy f into A` → `rename A to B`). Only the top of the stack can be reversed safely without invalidating downstream proofs. Undoing top-of-stack pushes its proven forward receipt onto the Redo stack; submitting any new ordinary mutating job clears the Redo stack and reclaims Redo-only backups immediately.

2. **Irreversible actions push a barrier onto the top of the Undo stack.**
   - *Rationale:* Preserves ADR-0084's rule: if the user runs `file.delete_permanent`, `file.undo` MUST report the permanent-delete barrier rather than silently jumping backward over it to undo an earlier copy. (An explicit future "clear barrier" action is not auto-triggered by `Ctrl+Z`.)

3. **Backup byte-budget enforcement with atomic FIFO eviction.**
   - *Rationale:* Every undo/redo entry records the exact byte size of its journal-owned overwrite backup files. Before pushing a new entry:
     - If the new entry's own backup exceeds `ops.undo_backup_max_mb`, the job still succeeds normally and pushes a concise "Backup exceeded undo size limit" barrier rather than failing the user's file operation or filling disk.
     - Otherwise, oldest entries at the bottom of the Undo stack are evicted (and their backup files deleted) until `len <= undo_max_steps` and `total_backup_bytes <= undo_backup_max_mb`.

4. **One active reverse/forward job at a time.**
   - *Rationale:* Neither `file.undo` nor `file.redo` is available while any mutating job is active, parked, paused, or recovered (same guard as ADR-0084).

## Risks / Trade-offs

- [Evicting old undo backups on disk if the process crashes mid-eviction] → Update journal metadata atomically first so evicted entries are no longer referenced, then sweep unreferenced backup blobs on startup (matching existing journal-orphan hygiene).
- [Redo of an undone Trash or Overwrite needs exact forward receipts] → Only arm Redo when the reverse job produces a complete, provable forward receipt (for example, undoing a Create or Move has a clean provable forward action; if an undone step cannot be safely redone, record an explicit Redo-unavailable reason honestly).

## Implementation decisions (pinned at apply, 2026-12-09)

These narrow the decisions above where the original design left a choice open.

5. **Which undone steps can be redone.** Redo is armed only when the completed reverse job has a provable forward action for every item:
   - every source effect was a `Relocated` (rename, move, multi-rename): redo relocates the same entry back, guarded by its recorded relocation identity exactly like undo;
   - the source was `mkdir` and every effect was a `Created` directory: redo creates the directories again (vacant destination required) and records fresh creation proofs.
   Every other undone step (copy, create-file, pack, overwrite restore, trash restore, split/combine, attribute changes) arms an honest redo-unavailable entry naming why ("Undo removed the copied files; Redo cannot recreate them", …). Undo never keeps extra copies of removed files just to enable redo, so there are no redo-only backups in this change; clearing the redo stack therefore reclaims nothing on disk.
6. **Redo stack entries are receipts of the undo job's realized effects.** A redo job's completion pushes a normal undo entry (original operation label kept), so undo → redo → undo cycles indefinitely. A redo job does not clear the redo stack; every other mutating submission does, at submission time.
7. **Ordering.** Undo entries stay sorted by source submission sequence; a job that finishes after a later-submitted one is inserted beneath it. Undo/redo are refused while any mutating job is unfinished, so no completion can land after a pop.
8. **Backup bytes.** Each `Replaced` effect records the byte size of its journal-owned backup at the moment the backup is taken. Eviction schedules the evicted entry's backups through the existing durable backup-cleanup records, so a crash mid-eviction is finished by the existing startup cleanup retry.
9. **Journal format.** A new queue-journal format version introduces stack semantics (push/pop/evict/redo records). Journals written by older formats replay with the old single-slot rule (newest record wins), so an upgraded queue opens with at most one undo entry and never resurrects an older, already-retired receipt. Compaction rewrites the stacks in the new format.
10. **Engine limits.** `helm-ops` owns an `UndoLimits { max_steps, max_backup_bytes }` value (defaults 20 steps, 512 MiB) set on the engine at open and updatable live, following the history-retention pattern; `helm-core` settings load it and each frontend passes it in.
11. **Managed-folder cleanup steps.** A managed quarantine apply or restore relocation stays undoable only while it is the newest undo entry, which keeps the existing managed-receipt contract: newer work retires its receipt. When newer work is armed above it, the step turns in place into a barrier ("Managed folder cleanup can be undone only as the latest step; apply or restore it again from Managed Folders"). Removing it from the middle of the stack would let older entries be undone across a step that was never reversed. Undoing a managed step arms a redo-unavailable entry, because a redo would put the item back into quarantine without its managed receipt.
