## 1. Core UI entry-point noop

- [x] 1.1 Wire `panel.drive_menu` as a successful no-op handler with `PaneArgs` in the workspace registry
- [x] 1.2 Replace tests that asserted permanent `CommandNotWired` for `panel.drive_menu`; keep a fail-closed guard on a still-unwired id (or equivalent)
- [x] 1.3 Prove dispatch succeeds with no path/tab/locations mutation (`helm-cli` / unit tests)

## 2. Locations query (API)

- [ ] 2.1 Add wire `LocationInfo` + `Query::Locations` / `QueryResult::Locations`; answer from `Workspace::list_locations` (`NoWorkspace` when closed)
- [ ] 2.2 Snapshot-guard + regenerate desktop frontend types
- [ ] 2.3 Unit/CLI coverage for the query (fixture drives when needed)

## 3. Desktop locations overlay

- [ ] 3.1 Extend chord resolver `executed` outcome to carry pane (from args); routing + suppress for locations overlay
- [ ] 3.2 Implement `LocationsOverlay` over `Query::Locations`; confirm → `locations.open` with target pane
- [ ] 3.3 Wire `main.tsx`: open locations overlay on successful `panel.drive_menu`; pane from args or `active_side`
- [ ] 3.4 Frontend unit tests (routing, pane carry, load/pick/dismiss helpers)

## 4. Docs

- [ ] 4.1 Update ADR-0051 / MVP-PLAN deferred line / `docs/running-helm.md` for Alt+F1/F2 locations menu

## 5. Product loop

- [ ] 5.1 Add locations-menu autorun (or e2e) scenario: open → pick fixture location → assert target pane path
- [ ] 5.2 Author/update `spine.json` + `e2e.json`; green `forge e2e run` (product-loop acceptance)
