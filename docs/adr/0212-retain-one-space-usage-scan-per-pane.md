# 0212. Retain one space usage scan per pane

- **Status**: Accepted
- **Date**: 2026-12-19
- **Area**: `helm-core` workspace and space usage
- **Related**: [ADR-0156](0156-retained-space-usage-scan.md), [dual-pane space usage](../../openspec/changes/archive/2026-12-19-dual-pane-space-usage/proposal.md)

## Context

ADR-0156 bounded the whole workspace to one retained scan. Opening Space usage
for a second drive therefore dropped the first drive's totals. People comparing
two folders need the first view to stay usable while the second scan runs.

## Decision

Retain up to one scan per pane. This replaces the single-root limit and
replacement policy in ADR-0156. All tabs can reuse a covering tree. When both
views share a scan and its owner starts another, keep the shared scan with
the pane still displaying it.

When roots overlap, the most specific root supplies the listing's sizes and
window decoration. Each listing has a single writer. Watch events reach every
covering tree. Clearing discards the tree displayed in the active pane, or that
pane's own retained tree if it is outside both roots.

## Alternatives considered

- One workspace scan prevents independent comparisons.
- One scan per tab makes worker and memory use grow with tab count.
- Two isolated scans repeat work when both panes display the same tree.

## Consequences

### Positive

Each view can progress while the other is blocked on disk I/O. Reusing an
existing tree still makes drilling into its folders immediate.

### Negative

Two independent scans can consume twice the worker and record budgets of
one scan. Clearing a shared tree removes its results from all readers.

### Neutral

Results remain session-only. Both panes use the existing window decoration
and change notification. The CLI waits for both roots within a single timeout.

## References

- [Archived design](../../openspec/changes/archive/2026-12-19-dual-pane-space-usage/design.md)
- [Space usage specification](../../openspec/specs/space-usage/spec.md)
