# 0186. Undo is a bounded LIFO stack with provable redo

- **Status**: Accepted
- **Date**: 2026-12-09
- **Area**: helm-ops / helm-core / helm-api / frontends
- **Related**: [multi-step-undo-and-redo](../../openspec/changes/archive/2026-12-09-multi-step-undo-and-redo/),
  [ADR-0084](0084-global-undo-is-one-durable-operation-slot.md) (amends its single slot and "no redo"),
  [ADR-0150](0150-windows-local-undo-uses-ntfs-file-identity.md)

## Context

ADR-0084 kept one global undo slot to prove the safety model first: durable
receipts, guarded reverse jobs and refusal of unsafe reversal. Users run several
renames, moves and copies in a row, and one Ctrl+Z too many could not be taken
back. The old slot also gave no bound on backup storage beyond "one step".

## Decision

1. **Strict LIFO stack, global.** `helm-ops` keeps a workspace-global undo stack.
   Only the top entry can be undone, because file operations form causal chains.
   Entries stay ordered by submission sequence; undo and redo are refused while
   any mutating job is unfinished, so no completion can land after a pop.
2. **Barriers stay barriers.** An irreversible step (permanent delete, unprovable
   trash, a backup over the byte cap) is pushed as a barrier entry. Undo stops at
   it and never skips past it to an older step. A managed-folder cleanup step
   turns into a barrier in place once newer work lands above it, because its
   receipt is only valid as the latest step.
3. **Bounded by steps and bytes.** `UndoLimits { max_steps, max_backup_bytes }`
   (settings `ops.undo_max_steps`, default 20; `ops.undo_backup_max_mb`,
   default 512) evict from the bottom. Eviction is journaled first, then backups
   go through the existing durable backup-cleanup records, so a crash
   mid-eviction is finished on reopen. Limits apply at open and live on save.
4. **Redo only where the forward step is provable.** Undoing a relocation
   (rename, move, multi-rename) or a mkdir arms redo with the realized effects as
   the receipt, guarded like undo. Every other undone step arms an honest
   "redo unavailable" entry with the reason. Helm keeps no extra copies just to
   enable redo. A redo job pushes a normal undo entry; any other mutating
   submission clears the redo stack.
5. **Journal format 15** adds push/pop/evict/redo records. Older journals
   replay with the single-slot rule (newest wins), so an upgraded queue opens
   with at most one entry and never revives a retired receipt.
6. **One surface for all frontends.** `file.redo` (Ctrl+Y, Ctrl+Shift+Z) joins
   `file.undo`; the undo query returns bounded stack summaries (newest first,
   at most 20) plus depths, used by `helm-cli undo --list`, the desktop queue
   controls and the TUI queue strip.

## Alternatives considered

- **Selective (out-of-order) undo** — rejected: later steps depend on paths that
  earlier ones created, so proofs would break.
- **Skip over barriers to undo older steps** — rejected: it would act on data the
  user saw as gone and break ADR-0084's refusal rule.
- **Keep removed files so every undo can be redone** — rejected: it doubles
  backup storage for a rare action; an honest "redo unavailable" is cheaper and
  clearer.
- **Remove a managed cleanup step from the middle of the stack** — rejected:
  older steps could then be undone across a step that was never reversed.

## Consequences

### Positive

- Several steps can be undone and redone in every frontend, with the same
  proofs and refusals as before.
- Backup storage for undo has a hard, user-set ceiling.

### Negative

- Redo covers relocations and mkdir only; other kinds show "redo unavailable".
- Barrier entries count 0 bytes toward the byte cap although they keep their
  backups until evicted; the step cap still bounds them.
- `Engine::with_undo_limits` (queue open) ignores a journal refusal while
  evicting; the over-limit entries stay until the next eviction or settings save,
  which reports it.

### Neutral

- ADR-0084's global scope, receipts, guarded reverse job and
  `file.multi_rename.undo` alias are unchanged.

## References

- Archive: openspec/changes/archive/2026-12-09-multi-step-undo-and-redo/
- Specs: openspec/specs/operation-undo/spec.md,
  openspec/specs/operation-engine/spec.md, openspec/specs/frontend-api/spec.md,
  openspec/specs/keymap/spec.md, openspec/specs/settings-store/spec.md
