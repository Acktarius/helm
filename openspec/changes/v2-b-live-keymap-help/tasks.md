## 1. Registered Help command and binding

- [x] 1.1 Register `ui.help_open` with NoArgs/UI metadata and a successful state-preserving core handler; add focused catalog, dispatch, and registry-query tests.
- [x] 1.2 Bind F1 in the shipped default keymap, update guarded registry/keymap snapshots deliberately, and prove rebinding or unbinding F1 changes core resolution without a frontend special case.
- [x] 1.3 Prove the new command through the headless CLI list/execute path and update the canonical key table plus downstream API/CLI/TUI/desktop compatibility checks.

## 2. Searchable live-keymap Help surface

- [ ] 2.1 Add the pure Help projector/loader with tests for fresh full-registry queries, stable grouping, all-token search across title/id/category/all chords, every alternate binding, and explicit `Unbound` rows.
- [ ] 2.2 Add Help to shared shell routing, overlay chord suppression, focus restoration, and the fn-bar's live-registry menu projection; test F1/palette/menu equivalence and absence of a new raw dispatch path.
- [ ] 2.3 Render the accessible native Help dialog and existing-token styles with labelled autofocus search, result announcement, semantic grouped rows, loading/error/empty states, reachable Close, native Escape, and no command execution or row motion.

## 3. Exact-WebKit Help acceptance

- [ ] 3.1 Add a packaged-WebKit Help fixture/helper and prove F1 opens the real dialog with search focus, complete registry id coverage, live titles/categories/all bindings, `Unbound`, and binding/category search.
- [ ] 3.2 Prove a real Config UI rebind appears after Help is reopened, the displaced chord is gone, fn-bar Menu and palette route to the same Help surface, and no workspace chord leaks while Help is open.
- [ ] 3.3 Prove Escape and Close restore the exact originating pane list, run command-boundary/contrast/row-motion guards, and keep the exact release-binary Help loop green.

## 4. Final V2-b acceptance and closure

- [ ] 4.1 Add an isolated discriminating fixture and pointer-driven exact-WebKit workflow for navigate → filter → select → copy → rename → view → find, using visible pointer controls for every action and asserting durable bytes/listings plus viewer/find outcomes.
- [ ] 4.2 Add the isolated keyboard-only exact-WebKit workflow for the same chain with no pointer actions, and prove every registered command is discoverable through both palette and Help while common actions retain their mouse surfaces.
- [ ] 4.3 Update user/running/V2 documentation, run the full frontend and affected Rust verification matrix plus production/release builds, run the complete Forge product loop, and archive V2-b as complete only when both input workflows are green.
