## Context

Helm Desktop is a Tauri 2 + SolidJS app. Bundling is currently off
(`bundle.active: false`); only two icon files exist; CI is
`workflow_dispatch`-only. The soak release gate (ADR-0063) defines that a
release tag needs green full-profile soak evidence — that gate is process +
docs, not something GitHub runners can run at full scale (~91 GB copy-tree).

This change turns on installers and a packaging workflow without claiming
signed/notarized builds until secrets exist, and without lying that Actions
enforces full soak.

## Goals / Non-Goals

**Goals:**

- Enable Tauri bundling with AppImage + deb, MSI, and macOS app + dmg.
- Complete icon assets required by Tauri bundlers.
- Ship `release.yml`: tag → draft GitHub Release; dispatch → dry-run artifacts.
- Optional signing secrets; unsigned success path when secrets are missing.
- Docs for local build, secrets, cut process; honest soak/packaging boundary.
- Update MVP-PLAN packaging bullet and checklist wording for installers.

**Non-Goals:**

- Auto-update / Tauri updater plugin.
- Flatpak, rpm, winget, store submission.
- Releasing `helm-cli` / `helm-tui` binaries.
- Changing `identifier` from `dev.helm.desktop`.
- Re-enabling push/PR CI for the main `ci.yml` workflow.
- Running full-profile soak inside Actions.

## Decisions

1. **Use `tauri-apps/tauri-action` (or current Tauri 2 equivalent) for the
   matrix build** rather than hand-rolled packagers — least custom glue; aligns
   with Tauri 2 stack already in `tech-stack.md`.
2. **Draft Releases on tag** — humans review assets before publishing; avoids
   accidental public unsigned releases looking “official”.
3. **Signing is opt-in via secrets** — empty secrets MUST NOT fail the job;
   Release body / docs state unsigned when applicable.
4. **Identifier stays `dev.helm.desktop`** — renaming is a one-line follow-up if
   store IDs demand it; not worth blocking installers.
5. **Soak gate remains human** — packaging workflow documents the prerequisite;
   it does not fail the build for missing soak evidence (cannot verify soak
   authenticity on the runner). Spec `soak-release-gate` is MODIFIED to match.
6. **New doc `docs/packaging.md`** — keep running-helm focused on driving the
   product; packaging gets its own page + AGENT-INDEX row.

## Risks / Trade-offs

| Risk | Mitigation |
| ---- | ---------- |
| Unsigned macOS/Windows flagged by OS | Document Gatekeeper/SmartScreen expectations; signing secrets path ready |
| Icon / Linux dependency gaps break CI | Mirror `ci.yml` WebKitGTK apt list; generate full icon set in-repo |
| Tag without soak | Docs + Release template checklist; process, not CI enforcement |
| `tauri-action` version drift | Pin action major/version; document local CLI parity |
| Draft Releases accumulate | Document cleanup; only cut tags intentionally |

## Migration Plan

1. Land config + icons + docs + workflow on `master`.
2. Prove with `workflow_dispatch` dry-run (artifacts exist).
3. First `v0.1.0` (or next) tag after soak evidence — draft Release reviewed
   manually; publish when ready.
4. Later: add signing secrets → same workflow produces signed artifacts without
   redesign.

Rollback: set `bundle.active` false and disable/delete `release.yml` if the
pipeline is harmful; no runtime user data migration.

## Open Questions

None blocking — resolved in brainstorm. Follow-ups (out of scope): app id
rename, auto-update, Flatpak/winget, CLI assets.
