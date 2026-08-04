# 0056. Locations list via dedicated Query::Locations

- **Status**: Accepted
- **Date**: 2026-08-04
- **Area**: helm-api / helm-core / helm-desktop
- **Related**: openspec/changes/archive/2026-08-04-phase-2b-ii-locations-menu/,
  ADR-0002, ADR-0017, ADR-0032, ADR-0051, ADR-0052

## Context

Core already owns a Locations registry and `locations.list` / `locations.open`,
but the list command discards its `Vec`, so desktop could not read locations
over the wire the way hotlist/history do. Alt+F1/F2 needed a frontend menu
without inventing a second registry. Embedding locations on every workspace
snapshot would bloat a frequent payload for a rarely opened overlay.

## Decision

Expose the Locations registry through a dedicated, workspace-scoped
`Query::Locations` returning a bounded list of wire `LocationInfo` values
(id, label, kind, root). Fail with typed `NoWorkspace` when closed.
Snapshot-guard the shape and regenerate frontend types. Wire
`panel.drive_menu` as a UI entry-point no-op (ADR-0051); the desktop opens
`LocationsOverlay` and navigates via `locations.open` with the chord's pane
(Alt+F1 left / Alt+F2 right; palette fallback = `active_side`).

## Alternatives considered

- **Return the list from `locations.list` command results** — rejected:
  command handlers discard payloads by convention; Query is the read path.
- **Frontend-only drive probe** — rejected: breaks P2 / ADR-0017.
- **Keep `panel.drive_menu` fail-closed; special-case the chord** — rejected:
  splits execute from UI open (ADR-0051 anti-pattern).

## Consequences

### Positive
- Overlay and `helm-cli query locations` share one wire path.
- Workspace snapshots stay lean (ADR-0002).

### Negative
- Optional refresh-on-query deferred; hotplug may need a prior
  `locations.list { refresh: true }` until a follow-up.

### Neutral
- Extends ADR-0051's no-op set to include `panel.drive_menu`.

## References

- Archive: `openspec/changes/archive/2026-08-04-phase-2b-ii-locations-menu/`
- Specs: `frontend-api` (Locations queryable), `desktop-overlays`, `workspace-session`
