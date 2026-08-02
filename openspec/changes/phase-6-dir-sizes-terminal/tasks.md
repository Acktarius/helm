## 1. Platform terminal launcher

- [x] 1.1 Add `TerminalLauncher` trait + `OsTerminalLauncher` + `FakeTerminal` in `helm-platform`; unit tests for Fake record / refuse
- [x] 1.2 Resolve `HELM_TERMINAL` (then platform default); typed not-configured error; unit tests

## 2. Core command + keymap

- [x] 2.1 Register `shell.open_terminal` in catalog/args/handlers; wire Workspace pane path → `to_os_path` → launch; refuse Unsupported with action hint; unit tests (Fake launcher + FakeVfs unsupported)
- [x] 2.2 Bind `F9` → `shell.open_terminal` in default keymap; keep `Space` → `select.toggle_size`; update resolve tests / snapshots

## 3. Dir-size product loop (existing core)

- [x] 3.1 Add helm-cli workspace / integration coverage that `exec select.toggle_size` lands computed size in `query window` for a known local fixture
- [x] 3.2 Confirm cancel-on-navigate still holds (existing unit tests green; note in e2e or docs — no rewrite)

## 4. helm-cli open-terminal + e2e

- [x] 4.1 Add `helm-cli terminal` / `open-terminal` + workspace `exec shell.open_terminal`; CLI tests with Fake or stub
- [x] 4.2 Add `scripts/e2e-dir-sizes-terminal.sh` covering dir-size query proof and terminal stub cwd record (plus non-local refuse)
- [x] 4.3 Wire `spine.json` + `e2e.json`; product-loop acceptance green `forge e2e run`

## 5. Docs + Phase 6 exit

- [ ] 5.1 Document F9 / `shell.open_terminal` / `HELM_TERMINAL` and Space dir-size e2e in `docs/running-helm.md`
- [ ] 5.2 Mark MVP-PLAN Phase 6 slices 6a–6f **shipped** and update Phase 6 exit for headless completeness
