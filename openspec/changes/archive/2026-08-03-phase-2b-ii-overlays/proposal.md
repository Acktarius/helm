# Proposal: phase-2b-ii-overlays

## Why

Phase 2B-ii still blocks MVP exit for discoverability: `Ctrl+P`, `Ctrl+D`, and
`Alt+Down` are bound in the default keymap, but the desktop has no overlays —
`palette.open` and `nav.history_list` fail closed with `CommandNotWired`, and
`hotlist.go` only works if you already know an entry name. A TC user cannot
discover unbound commands (including `ui.theme_cycle`) or use hotlist/history
from the GUI. Session restore and Playwright stay later slices.

## What Changes

- Desktop: three native `<dialog>` overlays — command palette, hotlist picker
  (with Add current), history list — following `NamePrompt` / `IntroOverlay`
  patterns; chords suppressed while open.
- Core: wire `palette.open` and `nav.history_list` as **successful no-ops**
  (retire permanent `CommandNotWired` for those two) so the shell can open UI
  on execute id.
- Desktop: for `hotlist.go` needing a name, show the hotlist picker instead of
  the generic name prompt.
- API: expose active-tab (or named-tab) directory history stacks via a bounded
  query so the history overlay does not invent paths (**snapshot-guarded**;
  regenerate frontend types).
- Autorun / product-loop smoke proving open→pick→effect for at least palette
  and hotlist on a real window.
- **Not in this change:** drive/locations menu, session restore, Playwright,
  hotlist persistence across restarts.

## Capabilities

### New Capabilities

- `desktop-overlays`: desktop UI for palette, hotlist, and history overlays —
  open/dismiss semantics, data sources, and pick actions.

### Modified Capabilities

- `frontend-api`: bounded query (or equivalent) for per-tab directory history
  stacks; types snapshot-guarded.
- `desktop-shell`: on successful execute of UI entry-point commands, open the
  matching overlay; suppress workspace chords while overlays own focus;
  route `hotlist.go` name-needed through the hotlist picker.
- `workspace-session`: `palette.open` and `nav.history_list` SHALL dispatch
  successfully as no-ops (no permanent `CommandNotWired`).
- `shell-acceptance`: autorun coverage for overlay open→pick smoke (palette
  and/or hotlist).

## Impact

- `apps/helm-desktop/frontend` — new overlay components; `main.tsx` wiring
- `crates/helm-core` — noop handlers for `palette.open` / `nav.history_list`
- `crates/helm-api` (+ generated TS) — history query / snapshot fields
- `apps/helm-cli` — query path if exposed on workspace CLI
- Tests: core registry/dispatch, frontend overlay units, desktop autorun e2e
- Closes F23 reachability for theme cycle via palette (binding still optional)

## Decision record

- ADR-0051 — UI entry-point commands succeed as no-ops; shell opens chrome
- ADR-0052 — Tab history via dedicated `Query::TabHistory`
