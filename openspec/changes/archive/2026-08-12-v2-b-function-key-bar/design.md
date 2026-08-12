## Context

V2-b makes the desktop discoverable. The command registry
(`Query::Commands` → `CommandInfo { id, title, category, bindings }`) and the
keymap already expose everything a button bar needs: F3–F9, Alt+F7, and Ctrl+P
are bound to real command ids, and `CommandInfo.bindings` reports the **live**
chords from the loaded keymap (not the compiled-in `default_binding`). The
Ctrl+P palette already reuses this seam. ADR-0068 mandates one workspace-wide
`CoreCommandGateway` for all product command dispatch, and the recent
`live-pane-chrome` work established the accessible chrome-button pattern (pure
projector → `<button aria-label aria-pressed>` → `execute(id)`), token-only CSS,
and centralized pane test-ids. The `mouse-pane-interactions` change established
the additive-optional v1 settings pattern (`pane_split_percent`) for a persisted
UI preference. This change composes those seams; it invents no new subsystem.

## Goals / Non-Goals

**Goals:**
- A persistent, clickable, hideable bottom bar giving every core file command a
  labelled home, acting on the active pane.
- Labels and key-caps sourced live from `Query::Commands`, so the bar can never
  drift from the keymap.
- A second discoverable surface for every listed command (palette + fn-bar),
  advancing the V2-b exit rule.
- Persist the hidden preference additively in the v1 settings schema.

**Non-Goals:**
- No per-pane fn-bars; one global bar acts on the active pane (classic TC model).
- No new keybindings, no new commands, no new mutation paths — buttons dispatch
  existing ids through the existing gateway.
- No editable/reorderable button set; the roster is fixed for this slice.
- Not the F1 help overlay (separate V2-b slice), though the menu button links to
  Help once that lands.

## Decisions

**D1 — Global bar acting on the active pane, not per-pane.** The TC bottom bar
is one row; copy/move/view act on whichever pane has focus. A per-pane bar would
duplicate the row and confuse which pane a click targets. The bar reads the
active pane from existing shell focus state and dispatches plain one-off
commands (the gateway routes them to the active pane exactly as the keystroke
does). *Alternative rejected:* two bars, one per pane — doubles vertical cost for
no gain.

**D2 — Buttons are a pure projection of `CommandInfo`.** A projector
(`fnBarButtons(commands)`, mirroring `sortHeaders.ts`) takes the roster of
target ids plus the `Query::Commands` result and returns
`{ id, title, keyCap, testId }[]`, where `keyCap` is derived from
`bindings` (the fn-key/chord for that id). The component renders buttons and
calls `execute(id)`. If a command is absent or unbound, the projector still
renders its title with an empty cap rather than crashing. *Alternative
rejected:* hardcoding `F3 View`, `F5 Copy` — guaranteed to drift from a
rebound keymap, violating the "generated from live keymap" V2-b principle.

**D3 — Overlay-opening buttons reuse the palette routing helper.** `palette.open`
and the right-end menu items (Settings/Help/Themes) are not plain executes — the
palette routes them through `routing.ts` (`shellOverlayForCommand` /
`shouldExecuteFromPalette`). The fn-bar reuses that exact helper so a button
opens the same overlay the palette would, keeping one routing rule. Plain file
commands (`file.copy`, etc.) still go straight through `execute(id)`.
*Alternative rejected:* bare `execute("palette.open")` from the bar — bypasses
routing and risks divergent overlay behavior.

**D4 — Hidden preference is an additive optional v1 setting.** Add
`ui.fn_bar_hidden: Option<bool>` (default `false`) following the
`pane_split_percent` precedent exactly: `UiSettings` typed field,
`RawUiSettings`/`RawUiSettingsOut` structs, `settings.toml.example`, the
`update_settings` boolean-apply block, `UiSettingsSnapshot`, `UpdateSettings`
field bag, and generated TS. No schema-version bump, no migration; older readers
ignore the key and legacy files default it. The shell reads it at startup
(`fnBarHiddenFromSettings`, mirroring `paneSplitFromSettings`) and writes via
`updateSettings` (which already dispatches through the gateway). *Alternative
rejected:* a new settings section or a version bump — unnecessary for one bool.

**D5 — Placement and dispatch stay in the shell.** The bar renders in `main.tsx`
between `<ProgressStrip>` and `<footer class="statusbar">`, inside `.app`. It
owns only presentation + the hidden toggle; it holds no file-panel or registry
domain state, and every dispatch is a registered `CoreCommandGateway` call site
in `core-command-boundary.inventory.json`. Test-ids live in a new `fnBarTestIds`
module; CSS uses `.fnbar__*` classes with design tokens only (the
`no-color-literals` guard applies).

## Risks / Trade-offs

- **[Command absent/unbound in a custom keymap]** → The projector renders the
  title with an empty key-cap and still dispatches by id; it never assumes a
  binding exists. Covered by a projector unit test with a stripped keymap.
- **[Active-pane ambiguity on click]** → The bar dispatches plain one-off
  commands that target the active pane through the existing gateway/focus path,
  identical to the keystroke; no new "which pane" logic is introduced. A
  Playwright test asserts a copy from the bar affects the focused pane.
- **[Vertical space cost]** → One row, and hideable via `ui.fn_bar_hidden`;
  the status bar and progress strip stay unchanged.
- **[Boundary bypass]** → New dispatch sites must be added to the boundary
  inventory or `coreCommandBoundary.test.ts` fails; this is a feature, keeping
  ADR-0068 intact.

## Migration Plan

Additive only. New settings key defaults to `false` (bar visible). No data
migration; existing settings files load unchanged. Rollback is removing the
component and the optional field — older readers already ignore the key.

## Open Questions

- Help menu item target: the F1 help overlay is a later V2-b slice. Until it
  lands, the menu's "Help" item routes to the existing help entry point (or is
  omitted); resolve when the help-overlay change is proposed.
