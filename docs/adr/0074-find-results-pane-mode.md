# 0074. Find results overlay a tab as a pane mode

- **Status**: Accepted
- **Date**: 2026-08-15
- **Related**: ADR-0041 (find session is a virtual listing), openspec/changes/archive/2026-08-15-find-feed-results-pane/

## Context

ADR-0041 deferred cross-directory feed-to-listbox ("incomplete until a later
slice"). The MVP behavior — selecting same-directory hits — left users with no
way to work with a full result set: Total Commander's loop is "feed to
listbox, then operate on the flat results in the panel". Two shapes were
considered for hosting results in a pane: reuse/replace the tab's
`ListingSession`, or overlay a view mode on the tab.

## Decision

A **per-tab find-results mode** overlays the tab: `Tab` keeps its concrete
`ListingSession` (real directory, sort state, epochs) alive underneath, and an
optional view state (index cursor into the workspace-global find session)
switches the tab's window query, cursor commands, and path resolution to the
find hit table. `Query::ListWindow` serves find hits (full-path rows);
`PaneChromeSnapshot`/`TabSnapshot` carry `listing_kind` + a query summary so
frontends can badge the pane. Selection, sort, and quick-filter are no-ops
over the overlay; any navigation exits back to the untouched directory; a fed
tab persists as its real directory. This extends ADR-0041's precedent
("frontends can attach results chrome to the existing window query shape
later") rather than reversing its rejection of `ListingSession` as the host.

## Alternatives considered

- **Enum on `Tab.session`** (`Listing | Find`) — architecturally purer but
  touches every `tab.session()` call site (sort/filter, epoch guards, watch,
  persistence, quick-view) and fights ADR-0041's recorded rejection.
- **Keep MVP same-dir selection + a separate results overlay only** — the
  dialog already does this; it doesn't give the panel loop (file commands,
  cursor, jump-from-pane) that feed-to-listbox exists for.

## Consequences

- File commands work on fed panes via full-path resolution (no basename join).
- Cursor-only v1: no selection/sort/filter of results; a later slice can add
  an index-based selection model over the hit table.
- The find session stays workspace-global; feeding replaces which pane views
  it, and a new `find.start` replaces what a fed pane shows.
