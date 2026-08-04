## 1. Bridge spike and feature gate

- [x] 1.1 Spike the Playwright ↔ WebKitGTK bridge under `xvfb`; pin the chosen crate/plugin versions once attach works
- [x] 1.2 Add a default-off Cargo feature on `helm-desktop` (e.g. `e2e-testing`) that enables the bridge only for e2e/CI builds
- [x] 1.3 Verify a default-feature build does not activate the bridge

## 2. Presentation hooks

- [x] 2.1 Add stable `data-testid` (or equivalent) hooks on left pane, right pane, and each pane's row list
- [x] 2.2 Confirm hooks are present after a normal listing render (unit or narrow frontend test if cheap; otherwise covered by smoke)

## 3. Playwright smoke suite

- [ ] 3.1 Add Playwright Test config + dependency under the desktop frontend (or sibling e2e package); document Node/Playwright browser install
- [ ] 3.2 Implement one smoke: start e2e-featured `helm-desktop` on a fixture dir, attach, assert dual panes + ≥1 row each, one key chord, DOM change
- [ ] 3.3 Fail clearly on attach timeout, placeholder frontend, or empty panes (no hang / false green)

## 4. CI and docs

- [ ] 4.1 Wire the Linux CI desktop job to build with the e2e feature, install Playwright deps, and run the smoke under `xvfb` without removing `HELM_UI_AUTORUN`
- [ ] 4.2 Update `docs/running-helm.md` with local smoke instructions; mark Playwright vs webview in-stack in `docs/tech-stack.md`

## 5. Product loop acceptance

- [ ] 5.1 Author `spine.json` + `e2e.json` (and script if needed) for build → xvfb smoke → assert exit zero
- [ ] 5.2 Run `forge e2e run` green — the change's product-loop gate
