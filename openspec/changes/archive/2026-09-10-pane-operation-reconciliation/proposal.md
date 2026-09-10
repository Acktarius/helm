## Why

Copy leaves marks ready for an accidental repeat, while moving or deleting the current item can leave no cursor and make Down jump to the first row. Background completion needs an explicit rule that preserves newer user choices and failed items.

Based on the [native pane audit](../../../../docs/reports/pane-audit-2026-09-09/REPORT.md) and [implementation plan](../../../../docs/reports/pane-audit-2026-09-09/PLAN.md). Implementation and renewed verification, including both final-review corrections, are complete; see [verification](verification.md) for evidence and platform limits.

## What Changes

- Capture submitted source scope and track successful, skipped, failed and cancelled items.
- Clear successfully copied source marks only when the selection is unchanged; expose Restore previous selection.
- Keep a useful nearest surviving cursor after Move/Delete and follow a successfully renamed item.
- Show pending-cut state without weakening clipboard ownership or single-consumption semantics.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `selection-model`: Operation-specific mark reconciliation and guarded restore.
- `workspace-session`: Source intent and cursor reconciliation tied to operation outcomes.
- `file-panel`: Completion feedback and restore affordance.
- `file-interchange`: Pending-cut presentation and ownership-safe reconciliation.
- `vfs-provider`: Optional object identity in internal listing metadata for verified rename continuity.

## Impact

Core workspace/operation integration, bounded observations, CLI product loop, desktop pane feedback and clipboard adapter. Depends on `pane-selection-contract`; consumes existing queue outcomes and `workspace-operations-redesign` without redesigning the queue. Coordinates captured transfer requests with `copy-move-dialog`. Ordinary refresh still clears old-epoch selection.

## Decision record

This change is recorded as [ADR-0107](../../../../docs/adr/0107-core-reconciles-operation-intent.md): core reconciles operation intent against verified identities.
