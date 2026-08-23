# v2-b-function-key-bar

## Why

V2-b's discoverability slice (D12) commits to a modernized Total Commander
function-key bar: the single surface where a mouse user sees, at a glance, that
F3 views, F5 copies, F8 trashes — and clicks them without knowing a keybinding.
Today those commands exist in the registry and keymap but have no persistent,
clickable home; the only mouse entry to most of them is the Ctrl+P palette,
which you must first know to open. This change gives every core file command a
visible, labelled button and satisfies the V2-b exit rule that each command be
reachable from at least two surfaces (palette **and** fn-bar).

## What Changes

- Add a global, hideable function-key bar rendered along the bottom of the
  desktop shell (between the progress strip and the status bar), acting on the
  **active** pane — mirroring the classic TC bottom bar, modernized.
- Render one clickable kbd-cap button per command: F3 `view.open`, F4
  `file.edit`, F5 `file.copy`, F6 `file.move`, F7 `file.mkdir`, F8 `file.trash`,
  F9 `shell.open_terminal`, Alt+F7 `find.start`, Ctrl+P `palette.open`. Each
  button's **label and key-cap are pulled live from `Query::Commands`** (the
  `title` and current `bindings`), never hardcoded — so the bar can never drift
  from the loaded keymap.
- Add a menu button at the right end that opens Settings / Help / Themes,
  routed through the same palette routing helper (`routing.ts`) so
  overlay-opening commands behave identically to invoking them from the palette.
- Dispatch every button through the workspace-wide `CoreCommandGateway`
  (`execute(id)`) per ADR-0068; register the new call sites in the command
  boundary inventory.
- Make the bar hideable: add an additive, optional `ui.fn_bar_hidden` boolean to
  the versioned v1 settings schema (default `false`), applied by the shell the
  same way `pane_split_percent` was — no migration, older readers ignore it.
- Add real-WebKit Playwright coverage: the bar renders live key-caps, clicking a
  button fires the mapped core command (observed via its effect), the menu
  button opens the routed overlays, and the hidden state persists across restart.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-discoverability`: The desktop SHALL offer a hideable, active-pane
  function-key bar whose buttons carry live command titles and bindings and open
  a routed Settings/Help/Themes menu — a second discoverable surface for every
  file command.
- `desktop-shell`: The shell renders and positions the bar and applies the
  persisted hidden state without taking ownership of file-panel or registry
  domain state; dispatch stays on the one `CoreCommandGateway`.
- `settings-store`: The v1 TOML schema gains an optional, defaulted
  `ui.fn_bar_hidden` boolean; legacy files load with it defaulted and older
  readers ignore it.
- `frontend-api`: `UiSettingsSnapshot` and the `UpdateSettings` field bag gain
  the `fn_bar_hidden` boolean across the snapshot-guarded boundary and generated
  TypeScript.
- `desktop-playwright`: A real-WebKit fixture proves live key-caps, button
  dispatch, the routed menu, and restart persistence through the product.
- `shell-acceptance`: Acceptance observes the core command dispatched by a bar
  button and the persisted hidden state, not presentation-only DOM changes.

## Impact

Frontend-heavy with one additive settings field. Touches: `helm-core`
`settings.rs` (`UiSettings` + raw structs + `settings.toml.example`) and the
`update_settings` apply path; `helm-api` `UiSettingsSnapshot` / `UpdateSettings`
and the schema snapshot; generated desktop TypeScript; the SolidJS shell
(`main.tsx`) plus a new fn-bar component, projector, test-ids, and token-only
CSS; the command-boundary inventory; Playwright/acceptance fixtures. No new
dependency, no new core subsystem, no keymap change (bindings already exist), no
new mutation command — buttons reuse `Query::Commands`, `execute`, and the
existing overlay routing.

## Decision record

This change is recorded as ADR-0069 (docs/adr/0069-discoverability-chrome-projects-the-command-registry.md).
