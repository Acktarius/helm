# 0107. Core reconciles operation intent against verified identities

- **Status**: Accepted
- **Date**: 2026-09-10
- **Area**: Workspace, listing, operations and native clipboard
- **Related**: [Operation reconciliation archive](../../openspec/changes/archive/2026-09-10-pane-operation-reconciliation/), ADR-0106

## Context

A queued operation outlives the user's original pane state. Clearing marks at
submission loses retryable sources; clearing them at completion can erase newer
input. A removed current row needs a useful nearby survivor, but a reused row ID
or matching basename does not prove file identity. Clipboard publication and
ownership observations introduce the same stale-result problem across native calls.

## Decision

Keep operation intent and completion reconciliation in core. Capture source rows,
listing slot stamps and interaction revisions under the source listing lock when a job is accepted. Never adopt a replacement’s identity at completion. Apply proven
per-file outcomes only while that context remains valid, retain retryable outcomes,
and let newer input win. Keep one bounded previous Copy selection per tab; restore
it only through an explicit shared command.

Resolve rename continuity with optional provider object identity collected by
listing workers. Keep that metadata internal; pane commands perform no additional
provider reads. Missing evidence declines continuity, and generic epoch changes
still invalidate old IDs and snapshots. A matching name alone is never evidence.

Keep staged Cut state separate from marks and the accepted Paste job. Include Cut sources in partial outcome proof even after marks or cursor change. Native
publication must return evidence belonging to that exact write. Later observations
name the captured core offer token and recheck tracker revision before reporting
loss through the command bridge. Platforms without an atomic ownership-check-and-
clear operation observe loss but retain native content.

Frontends render core results. Desktop refreshes Workspace and then bounded visible
row windows after terminal job responses, clipboard actions and observed ownership
loss. Coalesce overlapping refreshes; never activate another pane or tab.

## Alternatives considered

- **Clear marks at submission** — loses the distinction between accepted,
  successful and retryable work.
- **Reconcile selection in every frontend** — duplicates product rules and leaves
  the CLI unable to prove desktop behavior.
- **Restore by basename or old EntryId** — can select an unrelated replacement.
- **Sample current clipboard ownership after writing** — can adopt a takeover as
  our own offer; evidence must come from the publication itself.
- **Always clear after a successful pasted move** — separate check and clear calls
  can erase another application's replacement clipboard content.

## Consequences

### Positive

Marks and cursor continuity have one headless implementation. Newer input and
clipboard offers remain authoritative. Native acceptance tests presentation and
real input without recreating core rules.

### Negative

Providers without identity evidence cannot promise rename continuity. Bounded
capture state and per-row internal identity metadata consume additional memory.
Ownership observation requires a periodic native check while an offer is tracked.

### Neutral

File Undo remains separate from selection restore. Generic refresh still clears
old-epoch selection. Windows/macOS compilation does not replace native runtime
acceptance; macOS retains consumed content where atomic clearing is absent.

## References

- [Archived design](../../openspec/changes/archive/2026-09-10-pane-operation-reconciliation/design.md)
- [Selection model](../../openspec/specs/selection-model/spec.md)
- [File interchange](../../openspec/specs/file-interchange/spec.md)
- [Provider metadata](../../openspec/specs/vfs-provider/spec.md)
- [Native audit evidence](../reports/pane-audit-2026-09-09/verification/operation-reconciliation/REPORT.md)
