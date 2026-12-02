# 0158. Match pane chrome to the listing source before publishing

- **Status**: Accepted
- **Date**: 2026-12-02
- **Area**: Desktop file panel and frontend API
- **Related**: [ADR-0143](0143-manual-refresh-keeps-cache-under-a-fresh-source.md) and [the archived change](../../openspec/changes/archive/2026-12-02-conflicts-undo-and-folder-loading/proposal.md)

## Context

The desktop asks core for the pane path and breadcrumbs separately from the visible row window. A navigation can finish between the two replies. Both replies can belong to the same tab while describing different folders. Publishing them together puts the new folder’s rows under the old path.

## Decision

Core supplies the same listing source identity in pane chrome and in the bounded window for a directory or a pane of Find results. Before publishing a full update, the desktop compares the two identities. If they differ, it retries within a fixed budget. If that budget runs out, the mismatched pair stays off screen until a later update succeeds.

While scrolling or streaming within the displayed source, the desktop reuses its breadcrumbs and requests just the visible window. When that window reports a source change, the desktop obtains a matching pair before it publishes the new rows. The chrome field is optional on the wire so existing observations remain readable.

## Alternatives considered

- Reuse chrome based on the tab ID alone. The same tab survives navigation, so this permits the original race.
- Fetch chrome on every scroll or listing batch. This would add a query each time the visible window moves, even when the path stays the same.

## Consequences

### Positive

The breadcrumb, progress count and rows describe the same source, and ordinary scrolling still costs one bounded query.

### Negative

Navigation that overtakes an outstanding query can require another round trip. A sequence of rapid navigations can delay publication until the next update.

### Neutral

Source identity identifies the listing session. Batches can change the rows within that session. The initial sorted reveal and cached refresh retain their existing behavior.

## References

- [File panel contract](../../openspec/specs/file-panel/spec.md) and [frontend API contract](../../openspec/specs/frontend-api/spec.md)
- [Native observations and timings](../reports/ux-audit-2026-11-19-phase5/README.md)
