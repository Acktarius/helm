## 1. Workspace quick-view state

- [x] 1.1 Add `quick_view_enabled` + `quick_view_session` on Workspace; `sync_quick_view()` from active cursor path (dirs clear session, keep enabled); unit tests toggle + cursor sync + F3 independence
- [x] 1.2 Register `view.quick_toggle` in catalog/args/handlers; expose quick-view window query API (CLI/`query quick-view`)

## 2. Keymap + wiring

- [x] 2.1 Bind `Ctrl+Q` → `view.quick_toggle` in default keymap; update snapshots / resolve tests
- [x] 2.2 Hook cursor mutation paths to `sync_quick_view` while enabled; integration tests

## 3. helm-cli product loop

- [x] 3.1 helm-cli workspace support for `exec view.quick_toggle` + `query quick-view`; CLI/integration tests
- [x] 3.2 Add `scripts/e2e-quick-view.sh` (toggle on → preview → cursor move → new preview → toggle off → listing still queryable)
- [x] 3.3 Wire `spine.json` + `e2e.json`; product-loop acceptance green `forge e2e run`

## 4. Docs / MVP-PLAN

- [ ] 4.1 Document Ctrl+Q / `view.quick_toggle` in `docs/running-helm.md`; update MVP-PLAN Phase 6c notes
- [ ] 4.2 Docs checked against implementation; e2e confirmation at verify
