# Proposal: phase-2b-ii-locations-menu

## Why

Alt+F1/F2 remains the last deferred §7.1 navigation chord on the desktop:
`panel.drive_menu` is still permanently `CommandNotWired`, while core already
ships `locations.list` / `locations.open`. A TC user cannot switch drives from
the GUI. Session restore and Playwright have shipped; this closes the remaining
2B-ii discoverability gap without connection-manager chrome.

## What Changes

- Core: wire `panel.drive_menu` as a **successful UI entry-point no-op**
  (`PaneArgs`, no workspace mutation) — same ADR-0051 pattern as
  `palette.open` / `nav.history_list`.
- API: add bounded `Query::Locations` / `QueryResult::Locations` with wire
  `LocationInfo` (id, label, kind, root); snapshot-guard + regenerate TS.
  (**BREAKING** for API consumers that exhaustively match `Query` /
  `QueryResult` — version narrative via snapshot update.)
- Desktop: `LocationsOverlay` listing locations; open after successful
  `panel.drive_menu`; confirm → `locations.open` with id + target pane
  (Alt+F1 left / Alt+F2 right from keymap args; palette fallback =
  `active_side`).
- Routing / chord suppress / fail-closed tests / docs (MVP-PLAN deferred line,
  ADR-0051, running-helm) updated accordingly.
- Product-loop proof: open menu → pick fixture location → pane path changes.
- **Not in this change:** saved-connection connect UI, discovery candidates in
  the menu, TUI locations chrome.

## Capabilities

### New Capabilities

_(none — extends existing overlay / locations / API surfaces)_

### Modified Capabilities

- `desktop-overlays`: locations/drive menu overlay open/dismiss/pick semantics.
- `frontend-api`: `Query::Locations` + `LocationInfo` wire types.
- `desktop-shell`: open locations overlay on `panel.drive_menu`; carry pane;
  suppress chords while open.
- `workspace-session`: `panel.drive_menu` SHALL dispatch successfully as a
  no-op (no permanent `CommandNotWired`).
- `command-registry`: drive-menu entry is the no-op + frontend locations path
  (retire “must remain fail-closed forever” reading for this id).
- `shell-acceptance` / product loop: autorun or e2e coverage for drive menu
  open→pick→navigate.

## Impact

- `crates/helm-core` — attach `panel.drive_menu` noop; update registry docs/tests
- `crates/helm-api` (+ generated TS) — Locations query / LocationInfo
- `apps/helm-desktop/frontend` — LocationsOverlay, routing, resolver pane carry
- `apps/helm-cli` — prefer Query path for locations where useful; update
  fail-closed integration test
- Docs: MVP-PLAN, ADR-0051 consequences, `docs/running-helm.md`
- Tests: core dispatch, API snapshot, frontend units, desktop product loop

## Decision record

- ADR-0056 — Locations list via dedicated `Query::Locations`
- ADR-0051 — amended: `panel.drive_menu` joins UI entry-point no-ops
