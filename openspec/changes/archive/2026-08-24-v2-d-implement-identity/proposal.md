## Why

The V2-d identity pick is recorded (ADR-0072, `design/identity/DECISION.md`):
Night Helm Mk II with full Phosphor-regular icon adoption. This change makes
the pick real — tokens, icons, density modes, and the motion/empty-state feel
on the desktop, and the identity's colors on the TUI as far as terminal
constraints allow. V2-PLAN §4's V2-d exit requires the picked identity live on
both frontends with all CI gates green.

## What Changes

- **Tokens (`tokens.css`):** the `night-helm` block updates to Mk II values;
  the `light` theme is re-picked to Night Helm Mk II's "day watch" variant
  (navy-tinted paper, brass accent at hue 85) in both declaration sites (the
  explicit block and the system-mode media query — parity-checked). The base
  dark theme is untouched. `check-contrast.mjs` gains the `light` theme in the
  inactive-cursor gate (a freshly re-picked theme inherits no legacy
  exemption).
- **Icons:** all nine hand-drawn inline-SVG surfaces in the desktop frontend
  (entry icons, empty-directory, drive-menu, the seven provider glyphs,
  warning, no-tab, tab close, empty-queue) swap to vendored Phosphor regular
  glyphs (MIT, license text vendored). Same class names, same `data-testid`
  hooks, same `currentColor` recoloring.
- **Density modes:** new optional `ui.density` setting
  (`compact | default | comfortable`), Rust-first through the settings store,
  `helm-api` wire types (+ schema snapshot), workspace apply, dispatch, and
  CLI — additive within settings v1, defaulted when absent. The frontend maps
  it to a `data-density` root attribute; `--row-height`/`--row-icon` re-pick
  per density (18/12, 22/14, 26/16 px); `FilePanel`'s duplicated `ROW_HEIGHT`
  constant is replaced by reading the token, so the virtualizer follows the
  CSS. A density control joins the appearance section of the settings overlay.
- **Motion / empty states / intro:** the "Steady Helm" polish inside the
  existing 80/160/200 ms budget — hover/focus feedback on fn-bar, breadcrumbs,
  and sort headers at `--motion-fast`; overlay entrances at `--motion-med`;
  empty states and the first-run intro inherit the Phosphor glyphs and the
  entrance treatment. The no-motion-on-rows gate and perf baseline stay green.
- **TUI:** `theme.rs` carries the Night Helm identity as truecolor navy/brass
  when the terminal advertises it (`COLORTERM=truecolor|24bit`), falling back
  to today's named terminal colors otherwise. `theme.rs`-scoped change only.
- **Deferred out of this change:** the V2-d soak and R9 real-GPU closure
  (hardware plan in DECISION.md; purchase triggers on V2-c completion).

## Capabilities

### New Capabilities

<!-- none — every surface extends an existing capability -->

### Modified Capabilities

- `desktop-theming`: Night Helm signature requirement updates to Mk II (light
  counterpart, gated inactive-cursor indicator); new requirements for the
  Phosphor identity icon set and for row-density modes driven by role tokens.
- `settings-store`: v1 UI settings additionally carry an optional row-density
  choice (additive, defaulted, validated like the fn-bar flag).
- `desktop-config-ui`: density is selectable from the desktop window's
  appearance section.
- `helm-tui`: the night-helm theme choice renders identity colors on
  truecolor terminals, named-color fallback elsewhere.

## Impact

- **Rust:** `crates/helm-core` (settings schema/parse/serialize, workspace
  `update_settings`, dispatch), `crates/helm-api` (wire types + public schema
  snapshot), `apps/helm-cli` (settings field), `apps/helm-tui/src/theme.rs`
  only (V2-c work owns the other TUI files).
- **Frontend:** `tokens.css`, `base.css`, `theme.ts`-adjacent density
  application, `panel/FilePanel.tsx` + `panel/window.ts` tests,
  `panel/paneLocations.ts`, `main.tsx` icon components, `queue/JobPanel.tsx`,
  `overlays/` appearance section, new vendored `icons/` module,
  `scripts/check-contrast.mjs` gate list.
- **Gates that must stay green:** vitest (incl. `no-color-literals`,
  source-guard tests), `check:contrast`, `check:row-motion`,
  `check:perf-baseline`, `cargo test` (schema snapshot regenerated
  deliberately), Playwright config-ui spec.
- **Sequencing:** desktop work proceeds now; the TUI task runs last and
  touches only `theme.rs` to avoid colliding with the in-flight V2-c change.

## Decision record

This change is recorded as ADR-0072
(`docs/adr/0072-night-helm-mk2-identity-with-phosphor-icons.md`).
