## Context

ADR-0072 fixed the identity; `design/identity/DECISION.md` is the contract and
`design/identity/candidates.mjs` (`night-helm-mk2`) holds the exact token
values, pre-validated against the shipped contrast gate's math. The scout map
of the implementation surfaces (theme plumbing, settings plumbing, the
`ROW_HEIGHT` duplication, the nine icon sites, the TUI theme layer, the CI
gates) is reflected in the decisions below. The V2-c TUI connection-manager
change is in verify in a parallel session with uncommitted edits across
`apps/helm-tui` — everything except `theme.rs`.

## Goals / Non-Goals

**Goals:**

- Night Helm Mk II live on the desktop: updated `night-helm` block, the light
  theme re-picked as its "day watch" companion, Phosphor icons everywhere the
  hand-drawn set renders today, density modes, Steady Helm polish.
- The identity's colors on the TUI where terminals can show them.
- Every existing CI gate green; the settings store's compatibility rules
  honored (v1, additive, defaulted).

**Non-Goals:**

- No new theme value (`ThemeChoice` stays `system|dark|light|night-helm`);
  the base dark theme keeps its current generic values.
- No keymap/binding changes (density is picker-driven like theme; no new
  chord).
- No soak, no R9 closure, no packaging — release-cut mechanics come after.
- No icon additions beyond replacing what exists (no speculative glyphs).

## Decisions

**D1 — Light theme becomes day watch, not a fourth theme.** The identity
needs a light face; `ThemeChoice` already has `light`. Re-picking its role
values keeps Rust, the CLI, the config UI, and the theme-cycle order all
untouched. *Alternative rejected:* adding `night-helm-light` — a new wire
value through seven Rust surfaces for zero user-visible gain over re-picking.

**D2 — Icons vendor as a generated paths module, not raw SVG imports.**
Phosphor regular SVGs (256-grid, single `fill="currentColor"` path) vendor
into `src/icons/phosphor.ts` — one exported record of `viewBox` + path data
per glyph role, generated from the SVGs already fetched under
`design/identity/icons/phosphor/` (plus `browser` for no-tab and `tray` for
empty-queue), license text alongside. Components keep their names
(`EntryIcon`, `WarningIcon`, …), classes, and testids; only the SVG internals
change (fill-based instead of stroke-based). *Alternative rejected:* an icon
component library dependency — 13 glyphs don't justify a dependency, and the
no-color-literals/theming rules are easier to hold over a paths record.

**D3 — Density is a root `data-density` attribute mirroring the theme
mechanism.** Tokens re-pick per density (`:root[data-density="compact"]
{ --row-height: 18px; --row-icon: 12px; }`); absent or `"default"` means the
shipped 22/14 px. The setting is `ui.density` = `compact|default|comfortable`,
additive in settings v1 exactly like the fn-bar flag (defaulted when absent,
typed refusal on junk, round-trips). Applied before first render alongside
the theme and re-applied on `UpdateSettings`.

**D4 — The virtualizer follows the token; the constant dies.** `FilePanel`
reads `--row-height` from the root's computed style into a signal, re-read
when density changes (the settings observer that re-applies theme also bumps
it). Rows keep a fixed pixel height per mode; `window.ts` stays pure
(`Viewport.rowHeightPx` is now fed from the token). The source-guard test and
`window.test.ts` update with it. *Alternative rejected:* a TS density→px map
imported next to the CSS — that just duplicates the duplication.

**D5 — TUI truecolor via `COLORTERM`, `theme.rs` only.** When `COLORTERM` is
`truecolor`/`24bit`, the NightHelm arm maps to RGB values derived from the Mk
II dark tokens (navy surfaces, brass accent, sky directories); otherwise
today's named-color mapping stands. Tests live in `theme.rs`; `app.rs` tests
(V2-c's file) see no behavior change because test environments don't set
`COLORTERM` — collision with the in-flight change is avoided by construction.

**D6 — Contrast gate tightens with the re-pick.** `check-contrast.mjs` adds
`light` to `GATE_INACTIVE_CURSOR_FOR` (the mk2 light picks
`--cursor-outline-inactive` above 3:1); the pre-existing dark exemption
stays. The screenshot half of the Night Helm scenario is satisfied through
the existing autorun/Playwright harness after the swap.

## Risks / Trade-offs

- [Phosphor fills read heavier in dense rows] → the pick was made on mockups
  at exact sizes; density compact mode drops icons to 12 px where fills hold
  up better than strokes; verify by screenshot before closing.
- [helm-api schema snapshot churn] → the snapshot updates once, deliberately,
  in the density commit; `cargo test -p helm-api` proves it.
- [Parallel V2-c session collides in apps/helm-tui] → this change touches
  only `theme.rs` there, last, and never `app.rs`/`state.rs`/tests.
- [Density breaks the perf baseline] → row height changes the window
  arithmetic inputs, not the row rendering path; `check:perf-baseline` runs
  in verification.
- [Light re-pick surprises light-theme users] → it is the identity's light
  variant by design (ADR-0072); contrast-gated, and the old values remain in
  git history.

## Open Questions

- None blocking. TUI RGB values derive from the Mk II dark block; if a
  terminal renders them poorly during verification, the fallback mapping is
  the escape hatch.
