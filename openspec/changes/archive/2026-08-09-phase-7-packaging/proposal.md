# Proposal: phase-7-packaging

## Why

MVP Phase 7 still cannot ship installable builds: `tauri.conf.json` has
`bundle.active = false`, there is no release workflow, and no signing pipeline.
The checklist item “signed, installable builds on Linux/Windows/macOS” is
unchecked. Feature work through Phase 7 chrome and the soak gate is landed; the
next gate is release engineering so a `v*` tag produces real installers.

## What Changes

- Enable Tauri 2 bundling for `helm-desktop` with a complete icon set and
  platform targets: Linux AppImage + deb, Windows MSI, macOS app + dmg.
- Add `.github/workflows/release.yml`: on `v*.*.*` tags, matrix-build installers
  and attach them to a **draft** GitHub Release; `workflow_dispatch` dry-runs
  build + upload workflow artifacts without creating a Release.
- Wire **optional** signing/notarization secrets; when absent, builds succeed
  unsigned (or platform-default unsigned) and Release notes state that clearly.
- Document local `cargo tauri build`, the artifact matrix, secret names, and the
  cut process (tag after soak evidence).
- Clarify soak vs packaging: full soak remains a **human** process gate
  (`docs/soak.md`); packaging CI does not re-run full-profile soak.
- Update MVP-PLAN packaging status and the §5 checklist (installers exist;
  signed still open until secrets land).

**Not in this change:** auto-update channel, Flatpak/rpm/winget, `helm-cli` /
`helm-tui` release assets, store submission, changing the app identifier.

## Capabilities

### New Capabilities

- `desktop-packaging`: Tauri bundle configuration, icon completeness, and the
  installer artifact contract per OS (what a successful release build MUST
  produce).
- `release-workflow`: GitHub Actions release pipeline — triggers, matrix,
  draft Release publish, dry-run dispatch, optional-signing skip behavior, and
  documentation of secrets / unsigned caveats.

### Modified Capabilities

- `soak-release-gate`: correct the promotion contract so packaging CI is not
  required to enforce full soak inside Actions; tagging remains a human gate
  that consumes soak evidence recorded in `docs/soak.md`.

## Impact

- `apps/helm-desktop/tauri.conf.json`, `icons/`, possibly `Cargo.toml` / tauri
  CLI tooling for local builds.
- `.github/workflows/release.yml` (new).
- Docs: `docs/packaging.md` (and/or `docs/running-helm.md`), `docs/soak.md`,
  `docs/MVP-PLAN.md`, `docs/AGENT-INDEX.md` if a new doc is added.
- No `helm-api` / core product logic changes; P2 surface unchanged.
- Unsigned macOS/Windows installers are expected until secrets exist — honest
  docs, not silent “signed” claims.

## Decision record

This change is recorded as ADR-0066 (docs/adr/0066-desktop-packaging-draft-releases.md).
