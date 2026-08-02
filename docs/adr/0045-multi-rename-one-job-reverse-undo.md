# 0045. Multi-rename is one Engine job; undo is one reverse job

- **Status**: Accepted
- **Date**: 2026-08-02
- **Area**: helm-ops / helm-core / helm-cli / Phase 6 multi-rename
- **Related**: openspec/changes/archive/2026-08-02-phase-6-multi-rename/,
  ADR-0020, MVP-PLAN Phase 6 slice 6e

## Context

ARCHITECTURE §7.1 binds Ctrl+M to the multi-rename tool. Single-file
`file.rename` cannot batch-transform a selection. Phase 3a deferred undo
because multi-rename needs an inverse-operation model. MVP requires live
preview, apply as one queued operation, and harness-verified single-step undo,
VFS-generic via rename.

## Decision

- **Preview in core:** pure `multi_rename` rules (literal search/replace,
  `[C]` counter, case transforms) → preview rows with Collision/Invalid;
  no VFS writes. `Ctrl+M` → `file.multi_rename.preview`.
- **Apply as one job:** `JobRequest::MultiRename { pairs }` expands to ordered
  `MoveEntry` items. When a destination is still occupied by a participant,
  plan uses unique `.helm-mr-<i>` temps then finals — still one job.
- **Undo:** workspace single-slot inverse pairs; `file.multi_rename.undo`
  submits one reverse MultiRename job (gated on apply job `Completed`).
- **Ship CLI/core** (`helm-cli multi-rename` + e2e); desktop/TUI dialog chrome
  deferred. Regex-programmable rename scripting stays post-MVP.

## Alternatives considered

- **N separate Rename jobs** — rejected: not one user action; undo is N undos.
- **Core looping rename outside the engine** — rejected: breaks queue/journal/
  progress contract (P2).
- **General undo stack for all ops** — rejected as out of scope for 6e.

## Consequences

### Positive

- Selection batch rename shares the Engine with copy/move/delete.
- Undo is harness-provable as one reverse job.
- Temps keep swaps/chains correct without silent overwrite.

### Negative

- Undo slot is armed at apply submit (undo still requires Completed) — see
  finding F19; arm-on-completion would match the prose spec more tightly.
- Mid-cancel can leave intermediate temps under existing MoveEntry cancel
  semantics.

### Neutral

- Frontends later own the dialog; headless contract is commands + CLI.

## References

- `openspec/changes/archive/2026-08-02-phase-6-multi-rename/`
- `openspec/specs/multi-rename/spec.md`
- `docs/MVP-PLAN.md` Phase 6 slice 6e
