## 1. Terminal keymap + crate wiring

- [x] 1.1 Add terminal variant keymap data + `Keymap::layered` loader helper/tests in helm-core
- [x] 1.2 Wire `apps/helm-tui` Cargo.toml: ratatui, crossterm, helm-{api,core,ops,platform,vfs}
- [x] 1.3 Open/attach workspace+engine in helm-tui (queue dir policy parity with desktop)

## 2. Browse UI + key loop

- [x] 2.1 Dual-pane ratatui layout: paths, windowed rows, cursor/selection rendering
- [x] 2.2 Crossterm input → chord resolve → execute; redraw on state change
- [x] 2.3 Name-prompt mode for mkdir/rename (and create if registered)
- [x] 2.4 Conflict banner + resolve dispatch for Ask-parked jobs

## 3. File ops proof + docs

- [x] 3.1 Integration/smoke: F5 or mkdir settles via attached engine in tests
- [x] 3.2 Docs: running-helm + MVP-PLAN Phase 3½ status
- [x] 3.3 e2e/spine + brief; `forge e2e run` green
