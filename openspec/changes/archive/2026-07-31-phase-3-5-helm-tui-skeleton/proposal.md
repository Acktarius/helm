## Why

Phase 3½ proves P2 with a second real frontend: `helm-tui` must browse and drive F5–F8 through the same core as desktop/CLI, over a plain terminal (including ssh). The app is still an empty `main`; without this change Helm cannot run on a remote box without a display.

## What Changes

- Wire **ratatui + crossterm** into `apps/helm-tui` with an in-process `Workspace` + attached operation queue (same open/attach policy as the desktop shell).
- Dual-pane browse: windowed listings, path headers, cursor/selection from core.
- Terminal **keymap variant** data file layered over the default TC map.
- Key loop: resolve → execute; bottom **name prompt** for mkdir/rename/(create if present); **conflict banner** with resolve keys under Ask.
- F5–F8 (and Shift+Delete) reach the attached engine; progress/status line for jobs.
- Product-loop evidence: unit/integration tests (scripted backend where possible) + smoke that bindings and a file op settle.

**Not in this change:** viewer, palette/hotlist, themes polish, mouse-first UX, Phase 5 remotes, packaging/`cargo install` polish beyond a working binary.

## Capabilities

### New Capabilities

- `helm-tui`: ratatui second frontend — browse, terminal keymap, name/conflict prompts, queue-backed file ops.

### Modified Capabilities

- `keymap`: ship a terminal variant layered over the default map (alternates for chords terminals often steal).

## Impact

- **Apps:** `apps/helm-tui` (deps, modules, tests); possibly shared queue-dir helpers factored from desktop or duplicated thinly.
- **Crates:** `helm-core` keymap data for terminal variant; consume existing workspace/engine APIs (no API redesign expected).
- **Docs:** `docs/running-helm.md`, MVP-PLAN Phase 3½ status.
- **Deps:** ratatui, crossterm (per tech-stack); ADR if versions/approach need recording.

## Decision record

- **ADR-0026** — Second frontend is in-process `helm-tui` over the same core (terminal keymap variant as data; desktop-parity queue attach; no auto-resume).
