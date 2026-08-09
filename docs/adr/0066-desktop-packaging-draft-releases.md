# 0066. Desktop installers via Tauri bundling and draft GitHub Releases

- **Status**: Accepted
- **Date**: 2026-08-09
- **Area**: release engineering / helm-desktop
- **Related**: openspec/changes/archive/2026-08-09-phase-7-packaging/, ADR-0063, docs/packaging.md

## Context

MVP exit still required installable builds on Linux, Windows, and macOS, but
`bundle.active` was false, there was no release workflow, and signing material
may not exist yet. Auto-update, Flatpak/rpm/winget, and CLI/TUI release assets
were explicitly deferred. Full-profile soak cannot run on GitHub runners
(~91 GB, hours), so packaging CI must not pretend to be the soak gate
(ADR-0063).

## Decision

Ship Helm Desktop installers through **Tauri 2 bundling** (AppImage + deb, MSI,
app + dmg) and a **tag-driven** `.github/workflows/release.yml` that attaches
artifacts to a **draft** GitHub Release. `workflow_dispatch` dry-runs upload
workflow artifacts only. Signing/notarization secrets are **optional**: export
to `GITHUB_ENV` only when non-empty (`shell: bash` on all OSes) so empty
strings never reach tauri-action. Full-profile soak remains a **human process
gate** before cutting `v*` tags; packaging CI may remind operators in Release
notes but does not re-run or fail builds for missing soak evidence.

## Alternatives considered

- **Hand-rolled packagers / cargo-dist** — rejected: more glue than Tauri's
  own action for a Tauri app.
- **Require signing secrets before any release job** — rejected: blocks the
  MVP checklist on certificate logistics; unsigned path must succeed.
- **Enforce full soak inside `release.yml`** — rejected: runners lack
  reference hardware; would greenwash or always fail.
- **Publish Releases immediately (non-draft)** — rejected: unsigned builds
  must not look final until a human reviews assets.

## Consequences

### Positive
- `v*.*.*` produces reviewable installers on three OSes without waiting on
  Apple/Windows certs.
- Omit-empty signing avoids the empty-string cert-import failure mode.
- Soak and packaging stay honest about what each proves.

### Negative
- Unsigned macOS/Windows installers trip Gatekeeper/SmartScreen until secrets
  land.
- AppImage may still fail on hosts with broken linuxdeploy/AppImageLauncher;
  CI Ubuntu is the intended AppImage proof path.

### Neutral
- Auto-update, Flatpak/rpm/winget, and CLI/TUI assets remain follow-ups.
- App identifier stays `dev.helm.desktop` for this slice.

## References

- Archive: openspec/changes/archive/2026-08-09-phase-7-packaging/
- Specs: openspec/specs/desktop-packaging/spec.md, openspec/specs/release-workflow/spec.md, openspec/specs/soak-release-gate/spec.md
- Docs: docs/packaging.md, docs/soak.md
