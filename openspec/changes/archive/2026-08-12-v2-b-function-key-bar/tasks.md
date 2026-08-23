# Tasks

## 1. Settings field (additive, v1)

- [x] 1.1 Add `fn_bar_hidden: bool` to `UiSettings` (default `false`) in `crates/helm-core/src/settings.rs`, plus `Option<bool>` in `RawUiSettings`/`RawUiSettingsOut`, the save/parse wiring (mirror `first_run_seen`), and the schema-header comment.
- [x] 1.2 Add the key to `crates/helm-core/settings.toml.example` so the "example equals serialized defaults" test stays green.
- [x] 1.3 Apply the field in `Workspace::update_settings` (`crates/helm-core/src/workspace/commands.rs`) using the boolean `if let Some(x) = x` pattern from `show_hidden`; route through `dispatch.rs` and project into the settings snapshot.
- [x] 1.4 Add backward-compat unit tests: a legacy v1 file loads with `fn_bar_hidden` defaulted, an older reader ignores the key, and the flag round-trips through save/reload.

## 2. Wire + generated types

- [x] 2.1 Add `fn_bar_hidden: bool` to `UiSettingsSnapshot` and `fn_bar_hidden: Option<bool>` to the `UpdateSettings` field bag in `crates/helm-api/src/lib.rs`.
- [x] 2.2 Regenerate the API schema snapshot and the desktop generated TypeScript (`apps/helm-desktop/frontend/src/generated/api.ts`); confirm the snapshot guard passes with the updated fixture.
- [x] 2.3 Update the frontend settings consumer (`overlays/setting-controls.ts` `SettingsPatch`) and add a `fnBarHiddenFromSettings(settings)` reader mirroring `paneSplitFromSettings`.

## 3. Fn-bar projector and component

- [x] 3.1 Add a pure `fnBarButtons(commands)` projector (mirroring `panel/sortHeaders.ts`) that maps the fixed id roster (`view.open`, `file.edit`, `file.copy`, `file.move`, `file.mkdir`, `file.trash`, `shell.open_terminal`, `find.start`, `palette.open`) plus `Query::Commands` into `{ id, title, keyCap, testId }[]`; unbound/absent commands render an empty cap and still dispatch by id.
- [x] 3.2 Add `fnBarTestIds` and a `FunctionKeyBar` component rendering accessible `<button type="button">` caps (aria-label from title+binding) and a right-end menu button; file commands call `execute(id)`, while `palette.open` and the menu items route through `overlays/routing.ts` (`shellOverlayForCommand`).
- [x] 3.3 Add `.fnbar__*` styles in `styles/base.css` using design tokens only (respect the `no-color-literals` guard).

## 4. Shell wiring

- [x] 4.1 Render `<FunctionKeyBar>` in `main.tsx` between `<ProgressStrip>` and `<footer class="statusbar">`; gate visibility on `fnBarHiddenFromSettings(...)` read at startup; wire a toggle that persists via `updateSettings({ fn_bar_hidden })`.
- [x] 4.2 Register the new fn-bar dispatch call sites in `core-command-boundary.inventory.json` so `coreCommandBoundary.test.ts` passes.

## 5. Frontend unit tests

- [x] 5.1 Unit-test the projector: live key-caps from a default keymap, a rebound command's cap, and an unbound command rendering an empty cap while still dispatching.
- [x] 5.2 Unit-test that file-command buttons call `execute(id)` and that `palette.open`/menu items go through the routing helper (not bare execute).
- [x] 5.3 Unit-test the `fnBarHiddenFromSettings` reader and the toggle's `updateSettings` patch shape.

## 6. Playwright / acceptance

- [x] 6.1 Add `e2e/function-key-bar.spec.ts` (real WebKit): bar renders live key-caps; clicking F3 opens the viewer; the menu button opens the routed Settings overlay.
- [x] 6.2 Add restart-persistence coverage: hide the bar, restart, assert it stays hidden (`ui.fn_bar_hidden` persisted) — mirror `mouse-pane-interactions.spec.ts`.

## 7. Verify

- [x] 7.1 Run `cargo test` for the touched core/api crates and the settings backward-compat tests.
- [x] 7.2 Run frontend vitest, typecheck, the contrast/no-color-literals/row-motion gates, and regenerate the command-boundary inventory.
- [x] 7.3 Run `openspec validate v2-b-function-key-bar --strict` and confirm all artifacts pass.
