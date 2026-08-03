# Proposal: phase-7-ux-polish

## Why

Phase 7 of `docs/MVP-PLAN.md` calls for theme polish (light/dark + one signature
theme), a motion pass, empty states, and a first-run keymap intro. Two gaps make
this more than a CSS pass: there is **no settings store anywhere** (the plan's
"versioned, human-readable config from Phase 2" does not exist), so a theme
choice or a first-run flag has nowhere to live; and empty/loading/failure
states in the desktop shell are scattered one-liners — an empty directory is
currently indistinguishable from a failed one.

## What Changes

- New `settings` module in `helm-core`: versioned (`version = 1`), typed,
  human-readable `settings.toml` at the platform data dir, following the
  `connections.rs` store pattern. Missing file → defaults; malformed or
  unknown version → fail fast with an actionable error; atomic save.
  Fields: `ui.theme` (`system | dark | light | night-helm`),
  `ui.first_run_seen`.
- `helm-api` gains `Query::Settings` and one typed
  `Command::UpdateSettings` (optional fields; snapshot-guarded). Frontend TS
  types regenerated.
- `helm-cli` gains `settings` show/set so the store is drivable headless (P2).
- Desktop theming: `[data-theme]` attribute switching in `tokens.css`;
  new **Night Helm** signature theme (deep navy + brass, picked from mockups
  in `design/signature-theme/`); `system` keeps `prefers-color-scheme`.
  Settings are applied before first render. A `ui.theme_cycle` command is
  registered (unbound by default).
- Motion pass: chrome-only transitions ≤200ms (tabs, queue strip, conflict
  card, name prompt, progress bar, empty-state entrance). Hard rule: zero
  transitions on `.row` — the virtualized scroll budget is untouched.
  `prefers-reduced-motion` degrades all of it to instant.
- Designed empty states behind one shared CSS pattern: empty directory
  (distinguished from still-loading via `WindowResult.complete`), no active
  tab, workspace load failure, job-panel empty, error boundary.
- First-run keymap intro: native `<dialog>` overlay rendered from live
  `Query::Commands` (grouped by category, real bindings), shown when
  `first_run_seen` is false; dismissal persists via `UpdateSettings`.

## Capabilities

### New Capabilities

- `settings-store`: versioned, typed, human-readable settings persistence in
  core — load/save semantics, failure modes, and headless (CLI) access.
- `desktop-theming`: theme selection via `data-theme` (system/dark/light/
  night-helm), the Night Helm palette, and the motion budget (chrome-only,
  reduced-motion).
- `first-run-intro`: the first-run keymap intro overlay driven from live
  command-registry data, with persisted dismissal.

### Modified Capabilities

- `frontend-api`: transport for the settings query and update command
  (typed, snapshot-guarded, transport-neutral).
- `file-panel`: the panel SHALL distinguish empty / still-loading / failed
  directories and render a designed empty state.
- `desktop-shell`: shell-level surfaces (workspace load failure, error
  boundary, no active tab, empty job panel) SHALL render designed empty or
  failure states, and the shell SHALL apply the persisted theme before first
  render.

## Impact

- **Code**: new `crates/helm-core/src/settings/`; `crates/helm-api` command/
  query enums + snapshots; `apps/helm-cli` settings subcommand;
  `apps/helm-desktop/frontend` (tokens.css, base.css, main.tsx, FilePanel,
  new intro/empty-state components); `apps/helm-desktop/src/state.rs`
  (settings store wiring).
- **API**: additive enum variants — **snapshot-guarded**, regenerated in the
  same change; no breaking change to existing variants.
- **Docs**: `docs/MVP-PLAN.md` (2B-ii "finished light/dark themes" delivered
  here); theme/config notes where the config contract is documented.
- **Deferred (not scope)**: reopening the intro (needs command palette),
  theme picker UI and keymap overlay files (config-UI change), soak,
  packaging, docs, budget hardening.

## Decision record

This change is recorded as four ADRs:

- ADR-0047 (docs/adr/0047-settings-store-in-core.md) — settings live in
  helm-core as a versioned TOML store
- ADR-0048 (docs/adr/0048-update-settings-optional-fields.md) — one
  `UpdateSettings` command with optional fields
- ADR-0049 (docs/adr/0049-theme-data-attribute-before-first-render.md) — theme
  is a `data-theme` attribute applied before first render
- ADR-0050 (docs/adr/0050-motion-budget-chrome-never-rows.md) — motion lives on
  chrome and never on rows, enforced by a gate

Deliberately not recorded as ADRs: the Night Helm palette values (a design
pick, not a boundary), the empty-state CSS pattern and the native `<dialog>`
intro (both narrow conventions inside one app, already specified in
`openspec/specs/desktop-shell/` and `first-run-intro/`).
