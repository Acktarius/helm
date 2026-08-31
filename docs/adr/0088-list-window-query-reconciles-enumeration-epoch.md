# 0088. Bounded list-window query reconciles enumeration epoch

- **Status**: Accepted
- **Date**: 2026-08-31
- **Area**: helm-core / selection model
- **Related**: openspec/changes/archive/2026-08-31-perf-scroll-and-flicker/,
  ADR-0011, ADR-0002

## Context

`EntryId`s are stable only within one enumeration of one directory
(ADR-0011). After a watch `Rescan`, the tab's enumeration epoch moves, and
cursor/selection readers that have not yet taken the mutable command path
must treat those ids as absent. The bounded list-window query is what the
panels poll, but it did not reconcile: it answered with no cursor and no
selection until the next keystroke ran `sync_enumeration_epoch`. Combined
with listing-event storms from a large streaming enumeration, the visible
highlight blinked off between batches.

The selection-model spec already allowed lazy clearing on the next access
that can mutate the tab, provided no reader resolves a superseded id in
the meantime. `query_list_window` already mutates the tab for pending
rebinds, so a reconciling read is not a new class of query.

## Decision

Before answering `Query::ListWindow`, reconcile the queried tab against its
listing session's enumeration epoch exactly as the command path does: clear
superseded state, rebind the cursor onto the entry carrying its recorded
basename when that name still exists, and cancel any directory-size job
captured against the superseded enumeration. This applies to any queried
tab, active or background. Other reads that are not this query still blank
when they see a moved epoch.

## Alternatives considered

- **Keep reconciling only on the next command** — rejected because the
  panels poll the window query, so the blank answer is what the user sees.
- **Tag `EntryId` with a generation** — rejected as a wire-format and
  holder-contract change for a problem the epoch check already solves
  (ADR-0011).
- **Let the frontend hold cursor/selection across a rescan** — rejected
  because that would make the UI a second source of truth.

## Consequences

### Positive

- After a rescan, the next window poll answers with the rebound cursor
  instead of a blank frame.
- Background tabs stop answering blank after their own rescans, not only
  the active tab.

### Negative

- A read path mutates tab state. That is already true of pending rebind in
  the same function; callers must treat `query_list_window` as a
  reconciling access, not a pure snapshot.

### Neutral

- Selection still clears on rescan; only the cursor basename rebind is
  restored.
- Forced window refetch on unchanged revision/total, and single-flight
  workspace refresh under listing storms, are file-panel refresh
  discipline, not this query contract.

## References

- Archive: openspec/changes/archive/2026-08-31-perf-scroll-and-flicker/
- Promoted spec: openspec/specs/selection-model/spec.md
- ADR-0011 (EntryId epoch discipline)
- ADR-0002 (bounded listing transfer)
