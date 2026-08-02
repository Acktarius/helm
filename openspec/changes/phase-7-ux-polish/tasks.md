# Tasks: phase-7-ux-polish

## 1. Settings store (helm-core)

- [x] 1.1 New `settings` module: `Settings` / `ThemeChoice` types, serde schema (`version`, `[ui]` section), defaults; TDD: defaults on missing file
- [x] 1.2 Loader failure modes: malformed TOML / unknown `version` / wrong field type fail fast naming the key; missing fields take defaults; TDD per spec scenarios
- [x] 1.3 Atomic save (temp file + rename); TDD: round trip preserves values; save creates file with all fields present

## 2. API surface + core wiring

- [x] 2.1 `Query::Settings` + `Command::UpdateSettings` (all fields optional) in `helm-api`, handled against the store; invalid theme value rejected with typed error, stored settings unchanged; regenerate insta snapshots
- [x] 2.2 Wire the store into the core session with injectable path (default: platform data dir), so CLI and desktop share it
- [x] 2.3 Regenerate frontend TS types (`npm run generate:api`) and fix any consumer fallout

## 3. CLI (P2 loop)

- [x] 3.1 `helm-cli settings` (show) and `helm-cli settings set <field> <value>` subcommands; unit tests
- [x] 3.2 `scripts/e2e-settings.sh` driving set → show → file-on-disk assertions, wired like the other phase e2e scripts

## 4. Theme command

- [x] 4.1 Register `ui.theme_cycle` in the command registry (no default binding), cycling system → dark → light → night-helm through `UpdateSettings`; registry snapshot updated

## 5. Desktop theming

- [x] 5.1 `tokens.css`: make explicit `[data-theme="dark" | "light"]` override the media query (system keeps `prefers-color-scheme`); add the `night-helm` block from the approved mockup, contrast-verified (body ≥4.5:1, indicators ≥3:1)
- [x] 5.2 `main.tsx`: query settings before mount, set `data-theme` on `<html>`, subscribe to `matchMedia` in system mode, live-update after `UpdateSettings`; vitest for the attribute-mapping logic
- [x] 5.3 Screenshot verification of all three themes against the release binary (dark, light, night-helm)

## 6. Motion pass

- [x] 6.1 Chrome transitions ≤200ms ease-out: tab strip, queue strip expand/collapse, conflict card + name-prompt entrance, progress-bar width, empty-state entrance; restate the zero-row-motion rule in `tokens.css` — queue-strip *collapse* is instant (element unmounts); see finding F25
- [x] 6.2 `prefers-reduced-motion` coverage for every animation; grep-verify no `transition`/`animation` targets `.row`; run `HELM_UI_AUTORUN=1` acceptance and compare frame percentiles

## 7. Empty states

- [x] 7.1 Shared empty-state CSS pattern (icon + title + hint)
- [x] 7.2 `FilePanel`: empty vs still-loading vs failed via `WindowResult.complete`; empty-directory state; vitest for the three-way condition
- [x] 7.3 `main.tsx` / `JobPanel`: workspace load failure (styled, actionable), ErrorBoundary fallback, no-active-tab, empty job panel copy

## 8. First-run keymap intro

- [x] 8.1 Intro overlay component: native `<dialog>`, content from live `Query::Commands` grouped by category, F-key commands prominent; shown only when `first_run_seen = false`
- [x] 8.2 Dismissal (Esc / Enter / button) → `UpdateSettings { first_run_seen: true }`; while open, no chord reaches the workspace; vitest for visibility, dismissal, chord isolation
- [x] 8.3 Screenshot verification: intro renders on first run, gone after dismissal (`settings.toml` shows the flag) — plus `HELM_UI_AUTORUN=intro`, which drives the real dismissal path and asserts the persisted flag via a fresh `Query::Settings`

## 9. Product loop + docs

- [x] 9.1 Product-loop acceptance: green `forge e2e run` (settings CLI loop + desktop theme/intro evidence)
- [x] 9.2 Docs sweep: `docs/MVP-PLAN.md` 2B-ii theme note updated; loader-schema comment next to the settings module (already satisfied by 1.1 — no second copy added); AGENTS.md config section cross-checked (`HELM_SETTINGS_FILE` added to `.env.example`; no `settings.toml.example` — judgment call recorded in the group review)
