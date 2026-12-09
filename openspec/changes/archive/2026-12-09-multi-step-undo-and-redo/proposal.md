## Why

Helm's global undo (`Ctrl+Z`) currently holds only one durable operation slot (`ADR-0084`) with no redo (`docs/roadmap.md` R1). Users performing a rapid sequence of renames, mkdirs, moves, and copies — or accidentally pressing `Ctrl+Z` once too often — expect a bounded multi-step undo history and an explicit Redo (`Ctrl+Y` / `Ctrl+Shift+Z`) backed by the same strong filesystem-identity safety proofs (`ADR-0150`).

## What Changes

- **Bounded Multi-Step Undo Stack:** extend the durable workspace-global undo store from 1 slot to a bounded LIFO history stack (`ops.undo_max_steps`, default `20`; `ops.undo_backup_max_mb`, default `512`) persisting in the operation journal with automatic FIFO eviction and disk-backup reclamation when step or byte caps are exceeded.
- **Explicit Redo (`file.redo`, `Ctrl+Y` and `Ctrl+Shift+Z`):** when a `file.undo` reverse job completes cleanly and its forward inverse can be proven safely, push it onto a bounded Redo stack. Any new non-undo/non-redo mutating job clears the Redo stack.
- **Preserved Safety Barriers & Proofs:** irreversible actions (permanent delete, unprovable rename/trash, external edits) remain explicit stack barriers — `file.undo` NEVER silently skips over a barrier to touch an older operation. Every step continues to verify strong platform identity proofs (Linux dev/ino, Windows NTFS volume+file ID per ADR-0150) and refuses stale or colliding state cleanly.
- **Undo/Redo Stack Inspection:** extend `Query::UndoStatus` (or additive stack fields) so CLI, Desktop (Undo/Redo controls + history tooltip/list), and TUI can show the next Undo and Redo actions, step count, and any active barrier reason.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `operation-undo`: evolve single-slot undo into a bounded multi-step undo stack with explicit redo, backup retention/eviction caps, and preserved barrier and proof invariants.
- `operation-engine`: track forward/reverse receipts across bounded undo/redo stacks and reclaim evicted overwrite backups atomically.
- `keymap`: bind `Ctrl+Y` and `Ctrl+Shift+Z` to `file.redo`.
- `settings-store`: add `ops.undo_max_steps` (default `20`) and `ops.undo_backup_max_mb` (default `512`).
- `frontend-api`: additive `file.redo`, redo status, and bounded undo/redo stack summary fields on `UndoStatusSnapshot`.

## Impact

- `crates/helm-ops`: multi-step durable journal schema migration (reading existing v1 single-slot journals seamlessly), backup byte accounting & FIFO eviction, redo stack tracking.
- `crates/helm-core` & `crates/helm-api`: `file.redo`, settings fields, `default.toml` bindings, registry & API snapshots.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: `helm-cli redo`, `helm-cli undo --list`, Desktop Redo button & Undo/Redo stack popover, TUI Redo command.
- Docs: update `docs/user-guide.md`, `docs/tc-migration.md`, `docs/roadmap.md` (R1); new ADR superseding/amending ADR-0084 on archive.

## Decision record

This change is recorded as ADR-0186 (docs/adr/0186-undo-is-a-bounded-lifo-stack-with-provable-redo.md), which amends ADR-0084.
