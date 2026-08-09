## 1. Bundle configuration and icons

- [x] 1.1 Enable `bundle.active` and set Linux/Windows/macOS targets (AppImage, deb, MSI, app/dmg) in `apps/helm-desktop/tauri.conf.json`
- [x] 1.2 Generate/complete Tauri icon set under `apps/helm-desktop/icons/` and update `bundle.icon` so bundlers do not fail for missing icons
- [x] 1.3 Verify local Linux bundling path works (`cargo tauri build` or documented equivalent) and record artifact paths for docs

## 2. Release workflow

- [x] 2.1 Add `.github/workflows/release.yml` with `v*.*.*` tag trigger and `ubuntu`/`windows`/`macos` matrix (Linux deps aligned with `ci.yml`)
- [x] 2.2 Wire Tauri build via tauri-action (or equivalent) for `helm-desktop`; upload installer artifacts
- [x] 2.3 On tag: create/update a **draft** GitHub Release with artifacts and a body that references `docs/soak.md` without claiming Actions ran full soak
- [x] 2.4 On `workflow_dispatch`: dry-run build + workflow artifact upload without creating a GitHub Release
- [x] 2.5 Document optional signing secrets; ensure missing secrets skip cleanly (unsigned success path)

## 3. Docs and plan status

- [x] 3.1 Add `docs/packaging.md` (local build, artifact matrix, secrets, unsigned caveats, tag cut process) and link from `docs/AGENT-INDEX.md`
- [x] 3.2 Update `docs/soak.md` release rule wording to the human-gate / packaging-CI-does-not-enforce contract
- [x] 3.3 Update `docs/MVP-PLAN.md` Phase 7 packaging bullet and §5 checklist (installers exist; signed still open)

## 4. Product-loop acceptance

- [x] 4.1 Prove dry-run path: `workflow_dispatch` evidence or local Linux bundle producing AppImage/deb; record steps for `forge e2e` / verify (BLOCKED with reason if GH Actions cannot be run from this environment)
