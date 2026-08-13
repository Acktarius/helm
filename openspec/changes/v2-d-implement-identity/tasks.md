## 1. Tokens — Night Helm Mk II + day watch

- [x] 1.1 Update the `night-helm` block in `tokens.css` to the Mk II values
      from `design/identity/candidates.mjs` (dark variant); re-pick the
      `light` theme to the day-watch values in BOTH declaration sites
      (explicit block and system-mode media query, kept identical)
- [x] 1.2 Add `light` to `GATE_INACTIVE_CURSOR_FOR` in
      `scripts/check-contrast.mjs`; run `npm run check:contrast` — all gated
      pairs green including the two newly gated inactive-cursor pairs

## 2. Icons — Phosphor regular everywhere

- [x] 2.1 Vendor the Phosphor regular glyphs as
      `src/icons/phosphor.ts` (viewBox + fill path data per role: dir, file,
      symlink, 7 providers, warning, close, empty, no-tab, empty-queue,
      drive-menu) generated from `design/identity/icons/phosphor/` plus
      fetched `browser`/`tray` glyphs; vendor LICENSE alongside
- [x] 2.2 Swap `EntryIcon` and `EmptyDirectoryIcon` (`panel/FilePanel.tsx`),
      the drive-menu icon, and the provider glyph table
      (`panel/paneLocations.ts`) to the vendored module — classes and testids
      unchanged; fix `panel__provider-icon`/`panel__drive-menu-icon` CSS for
      fill-based rendering
- [x] 2.3 Swap `WarningIcon`, `NoTabIcon`, tab-close (`main.tsx`) and
      `EmptyQueueIcon` (`queue/JobPanel.tsx`); vitest green (source-guard and
      DOM tests updated only where they asserted path data)

## 3. Density — Rust-first setting

- [x] 3.1 `crates/helm-core/src/settings.rs`: `DensityChoice`
      (`compact|default|comfortable`, parse/next/as_str), `UiSettings.density`
      + default, schema doc, parse/validate + serialize (Raw in/out); unit
      tests for legacy-load default, refusal, round-trip
- [x] 3.2 Wire through: `workspace/commands.rs` `update_settings`,
      `dispatch.rs`, `helm-api` `UpdateSettings.density: Option<String>` +
      `UiSettingsSnapshot.density`; regenerate the public-API schema snapshot
      deliberately; `apps/helm-cli` settings field + print line;
      `cargo test -p helm-core -p helm-api -p helm-cli` green
- [ ] 3.3 Frontend: apply `data-density` before first render next to the theme
      (extend `theme.ts`/boot path + the `UpdateSettings`/cycle observer);
      tokens re-pick `--row-height`/`--row-icon` per density in `tokens.css`
- [ ] 3.4 `FilePanel.tsx`: replace the `ROW_HEIGHT` constant with a
      token-read signal (re-read on density change); per-row height from the
      token; update `window.test.ts` usage and the source-guard test
- [ ] 3.5 Settings overlay: density listbox in the appearance section
      (mirroring the theme control: dispatch → re-query → applied value);
      extend the config-ui Playwright/e2e coverage for density selection

## 4. Steady Helm polish

- [ ] 4.1 Hover/focus feedback at `--motion-fast` on fn-bar buttons,
      breadcrumb buttons, and sort headers; overlay/menu entrances at
      `--motion-med` where missing — chrome only, tokens only
- [ ] 4.2 Empty states and first-run intro on the final look: Phosphor glyphs
      (via task 2 components), entrance treatment verified;
      `npm run check:row-motion` and full `npm test` green

## 5. TUI — identity colors, theme.rs only

- [ ] 5.1 `apps/helm-tui/src/theme.rs`: truecolor detection
      (`COLORTERM=truecolor|24bit`) selecting Mk II RGB values for the
      NightHelm arm (derived from the dark tokens), named-color fallback
      byte-identical to today; tests in `theme.rs` for both paths;
      `cargo test -p helm-tui --lib theme` green — do not touch other TUI
      files while V2-c is in flight

## 6. Verification and record

- [ ] 6.1 Full gate run: frontend `npm test` + `check:perf-baseline`,
      workspace `cargo test` for touched crates; screenshot of the running
      shell in night-helm dark and day-watch light (autorun/e2e harness) to
      satisfy the theming scenario
- [ ] 6.2 Write `spine.json` with capability→runtime rows (tokens/theme,
      icons, density end-to-end, TUI truecolor); confirm diff touches only
      the surfaces named in the proposal
