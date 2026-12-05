# 0174. Review managed folders through shared operations

- **Status**: Accepted
- **Date**: 2026-12-05
- **Area**: Workspace, managed settings, and operation history
- **Related**: [Archived change](../../openspec/changes/archive/2026-12-05-managed-folders-view/proposal.md), [ADR-0164](0164-managed-folders-use-an-open-location-bound-lease.md), [ADR-0170](0170-move-managed-folders-through-recoverable-quarantine.md)

## Context

Desktop and terminal users need to inspect managed folders, decide what to keep, and reverse a move through the same Operations controls they already use for other files. The CLI, desktop, and terminal also need to agree on which locations a keep-time setting affects. A shared receipt can outlive a session or appear in more than one queue's history, so a previous job alone cannot establish when it is safe to remove that receipt.

## Decision

Use the core managed store and workspace command registry for all three clients. Frontends request bounded report, preview, plan, and receipt windows. The core validates the proposed settings during preview and again during save. A location can override the shared keep time for its selected type. All other folders use their existing policies and safety checks. Settings carry the effective value's source separately from whether a location owns an override.

Confirm a workspace plan by its displayed identity, and submit its eligible folders as items in one reviewed operation. Each item must pass the live relocation checks. The group occupies one Undo slot, which can return all completed moves. The saved-plan CLI retains its per-folder job contract. A workspace Restore enters the same queue and can be undone.

Persist receipt provenance with the synchronized completion record. Scope retirement to the verified operation, the queue's durable identity, and the current restore owner in the managed configuration. On reopen, keep the receipt available when the proof is missing or ownership differs. Preserve completed effects of a reviewed batch while cancelling unfinished work so the generic mover cannot resume it.

## Alternatives considered

- Separate retention and preview logic in each frontend would allow the displayed candidate set to diverge from the CLI plan and the live checks.
- One workspace job per folder would use the single Undo slot for only the most recent folder in a confirmed batch.
- Recording receipt proof after completion would leave a crash window. Identifying ownership by a queue path would also conflate different queues that use that path over time.

## Consequences

### Positive

The clients share the same report and safety decisions. Users can preview a location's keep time without moving files, review the exact cleanup plan, and use Operations to undo a confirmed batch or Restore.

### Negative

Queue replay and compaction must preserve the information that binds a receipt to its operation. An ambiguous cleanup leaves the receipt in place for recovery or inspection.

### Neutral

The workspace and saved-plan CLI expose different job granularity while using the same cleanup checks. Project policy loading remains in the project-rules change. Frontends already display source paths supplied by the core.

## References

- [Managed Folders view specification](../../openspec/specs/managed-folders-view/spec.md)
- [Folder lease specification](../../openspec/specs/folder-lease/spec.md)
- [Archived Managed Folders view change](../../openspec/changes/archive/2026-12-05-managed-folders-view/proposal.md)
