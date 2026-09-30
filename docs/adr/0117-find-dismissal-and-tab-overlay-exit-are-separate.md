# 0117. Find dismissal and tab overlay exit are separate

- **Status**: Accepted
- **Date**: 2026-09-30
- **Area**: helm-core / helm-api / desktop / CLI / TUI
- **Related**: [Find archive](../../openspec/changes/archive/2026-09-30-workspace-find-redesign/), [ADR-0041](0041-find-session-virtual-listing.md), [ADR-0043](0043-quick-view-overlay-session.md)

## Context

One workspace search can feed multiple tabs while each tab retains its live
directory session. Closing the desktop dialog, stopping traversal, discarding
the shared search and returning one tab to its directory have different scopes.
Using navigation or global cancellation for a pane exit destroys state or affects
unrelated views. Frontend focus changes can also retarget an action unless the
tab identity is captured.

## Decision

Keep these lifetimes separate. Desktop Close, X, Escape and repeated Alt+F7 hide
the dialog and preserve its draft and shared search; hidden running searches use
bounded, rows-free status observations with Reopen and Stop. Stop retains partial
results. Explicit Discard removes the workspace search and its fed views after
core accepts the cancellation. TUI Escape retains its existing cancel semantics.
Expose `find.close_results` through the shared registry with an optional opaque
`tab` ID: a supplied ID addresses that live tab regardless of focus or movement;
omission uses the active tab at dispatch. Clear only that overlay without
navigation, history mutation, tab closure or directory-session replacement.
Preserve surviving listing state and refresh quick view and bounded projections.
Missing IDs fail; already-unfed live tabs are a no-op. Reject late observations
whose request ownership expired instead of restoring discarded or replaced state.

## Alternatives considered

- **Navigate to the current folder** — rejected because it may reopen the
  listing, alter history and lose cursor, selection or viewport state.
- **Cancel Find to leave one pane** — rejected because the search is shared
  and other tabs may still show its results.
- **Use one Escape contract across frontends** — rejected because desktop
  background searches and the existing terminal cancellation contract differ.

## Consequences

### Positive

Pane exit preserves context and cannot act on a replacement tab. Searches stay
queryable after Stop or desktop dismissal; their completion outcome remains honest.

### Negative

Desktop background observation and explicit discard require separate UI controls,
request invalidation and timer cleanup. Every new consumer must respect ownership.

### Neutral

The workspace still owns one shared Find session. Fed views keep their existing
selection, sort and quick-filter restrictions; their exit needs no default chord.

## References

- [Archived design and evidence](../../openspec/changes/archive/2026-09-30-workspace-find-redesign/design.md)
- [Find contract](../../openspec/specs/find-files/spec.md)
- [Desktop contract](../../openspec/specs/desktop-find/spec.md)
- [Review and product-loop receipts](../../design/workspace-refresh/evidence/workspace-find-redesign/review/README.md)
