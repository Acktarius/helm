# 0084. Global undo is one durable operation slot

- **Status**: Accepted; amended by ADR-0186 (bounded multi-step stack and redo)
- **Date**: 2026-08-30
- **Area**: helm-ops / helm-core / helm-vfs / helm-platform / frontends
- **Related**: openspec/changes/archive/2026-08-30-global-file-operation-undo/,
  ADR-0020, ADR-0025, ADR-0045

## Context

Helm could undo multi-rename, but other completed file operations were one-way
inside the product. Copy and move can span panes and finish after focus changes,
so pane-owned undo would make recovery depend on UI state. Safe reversal also
needs durable knowledge of the effects that actually completed, including
provider proofs, overwritten-entry backups, and exact trash receipts.

## Decision

Keep one workspace-global undo slot in `helm-ops`. Each completed mutating job
replaces the slot with either a versioned durable receipt or an explicit reason
that the action cannot be undone. A receipt records only successful semantic
effects and the guards needed to reverse them safely. Undo preflights those
guards and submits one ordinary journaled reverse job while the queue is idle;
it never performs filesystem work directly in a frontend or in `helm-core`.

Refuse undo when a path, proof, collision, recovery artifact, provider, or OS
trash capability no longer makes the full inverse safe. Permanent delete and
trash fallbacks without an exact restore receipt are never undoable. The slot is
single-step, has no redo, and is exposed through the same `file.undo` command and
bounded status query to CLI, desktop, and TUI. It is global rather than tied to a
pane, tab, selection, or focus.

## Alternatives considered

- **One undo slot per pane** — rejected because operations cross panes, finish
  asynchronously, and must behave the same in the pane-free CLI.
- **Run inverse calls directly in core** — rejected because that bypasses the
  queue's journal, checkpoints, progress, recovery, and provider negotiation.
- **Infer safety from path, size, and modification time** — rejected because
  same-size edits can pass weak checks and then be destroyed.
- **Keep an unbounded history or add redo** — deferred because one durable slot
  solves the immediate recovery need without retaining unlimited backup data.

## Consequences

### Positive

- Every frontend has one predictable undo action, independent of current focus.
- Reverse work uses the same durable engine path as original operations.
- Helm refuses unsafe reversal instead of overwriting or deleting newer data.

### Negative

- Providers that cannot return a strong proof or exact restore identity must
  report successful original work as unavailable for in-app undo.
- Journal-owned overwrite backups consume provider storage until the slot is
  replaced or spent, and their cleanup is another recoverable operation.
- A newer mutating action replaces the previous opportunity to undo.

### Neutral

- `file.multi_rename.undo` remains only as a compatibility alias for a matching
  global multi-rename slot.
- The UI can place the control globally because panes do not own undo state.

## References

- Archive: openspec/changes/archive/2026-08-30-global-file-operation-undo/
- Promoted specs: openspec/specs/operation-undo/spec.md,
  openspec/specs/operation-engine/spec.md,
  openspec/specs/frontend-api/spec.md,
  openspec/specs/keymap/spec.md
