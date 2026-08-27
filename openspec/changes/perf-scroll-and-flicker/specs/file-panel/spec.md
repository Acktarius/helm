# file-panel delta — perf-scroll-and-flicker

## ADDED Requirements

### Requirement: Listing-event storms do not disturb unchanged panes

A refresh of the workspace snapshot SHALL NOT force a bounded-window refetch
in a pane whose tab revision and listing total are unchanged **by value** —
snapshot object identity alone is not a reason to re-query. The
whole-workspace snapshot refresh the shell performs on listing-invalidation
events SHALL be single-flight with at most one queued trailing rerun, so a
stream of invalidation events (a large directory enumerating in batches)
collapses to a bounded number of workspace queries rather than one per event.

While one tab streams a large enumeration, a visible pane showing a different
tab SHALL keep rendering its cursor and selection without interruption: its
window queries are not forced by the stream, and (with the reconciling window
query of the `selection-model` delta) a rescan-moved epoch no longer answers
blank frames between reconciliations.

#### Scenario: An unchanged pane fetches nothing during a storm

- **WHEN** listing-invalidation events for one tab arrive in a burst and the
  other pane's tab revision and total do not change value
- **THEN** the other pane issues no forced bounded-window refetch for those
  events

#### Scenario: Workspace refreshes coalesce under a burst

- **WHEN** many listing-invalidation events arrive while one workspace
  snapshot query is already in flight
- **THEN** at most one further snapshot query is queued and runs after it,
  rather than one query per event

#### Scenario: The visible cursor does not blink during background streaming

- **WHEN** a background tab streams a 100k-entry enumeration to completion
- **THEN** the visible pane's cursor and selection highlight render
  continuously — no frame shows them absent because of the stream
