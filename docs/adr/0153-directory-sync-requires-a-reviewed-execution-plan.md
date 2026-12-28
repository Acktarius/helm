# 0153. Directory synchronization requires a reviewed execution plan

- **Status**: Accepted
- **Date**: 2026-11-30
- **Area**: Workspace, VFS, and operation engine
- **Related**: [Directory Compare and Sync](../../openspec/changes/archive/2026-11-30-directory-compare-and-sync/proposal.md), [ADR-0020](0020-engine-is-workspace-blind-one-event-bus.md)

## Context

A synchronization scan can outlive the filesystem state it observed. An entry, parent directory, or provider mount can change after the user reviews a preview. An incomplete scan leaves open whether an unmatched destination has a corresponding source.

## Decision

Keep comparison read-only. Require explicit approval of the preview digest before submitting a synchronization plan. The digest covers the proposed changes and the filesystem facts the user reviewed. Refuse deletions when incomplete scans cannot establish that removal is safe.

Submit the approved changes through the operation engine. Recheck the roots, provider routes, and entry identities at execution. Use provider operations that enforce the relevant identity and destination conditions at the point of mutation. Stop on failure and retain the outcomes of jobs that already completed. After restart, require a fresh review for any unfinished reviewed operation.

## Alternatives considered

- Submit generic operations after a single preflight. The filesystem could change between queue admission and mutation.
- Stage a whole tree before committing it. That would require additional storage and a recovery protocol for a tree-wide commit.

## Consequences

### Positive

The CLI, desktop, and terminal share one approval check. The queue retains outcomes for the operations it attempted.

### Negative

Synchronization stops if reviewed facts change or the provider cannot establish the required conditions. An interrupted run requires another scan and review.

### Neutral

An approval covers individual filesystem operations. A later failure leaves the results of earlier successful jobs in place.

## Amendment (2026-12-28)

Network shares take part when the server identifies its files, by `FILE_ID_INFO` or
the older 64-bit file index. Reviewed files are still checked by content before they
are replaced or removed. With the older index, results cannot be undone. A location without any
file IDs is refused with that reason. Roots are also compared by folder identity, so
one folder reached under two names is not synchronized with itself.

## References

- [Archived design](../../openspec/changes/archive/2026-11-30-directory-compare-and-sync/design.md)
- [Directory synchronization specification](../../openspec/specs/directory-sync/spec.md)
