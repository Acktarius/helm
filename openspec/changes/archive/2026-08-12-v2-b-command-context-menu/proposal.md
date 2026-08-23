## Why

V2-b makes existing commands discoverable without requiring prior keymap knowledge,
but file rows still have no right-click action surface. The live command registry,
pointer routing, overlay routing, and single desktop command gateway now provide the
seams needed to add that surface without creating a second source of product state.

## What Changes

- Add a compact file-row context menu whose ordered action roster is projected from
  live `Query::Commands` titles and bindings.
- Make right-click place the core cursor on the target row before the menu opens, then
  route chosen actions through the existing shell command path.
- Add complete menu keyboard, focus, dismissal, viewport-clamping, and accessibility
  behavior, including Shift+F10 from the focused file list.
- Add unit, desktop acceptance, and real-WebKit product coverage for cursor targeting,
  live registry projection, routed overlays/prompts, and observable command effects.
- Update V2-b documentation and the desktop command-boundary inventory.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-discoverability`: File rows expose a live-registry context menu with current
  command labels and bindings.
- `desktop-shell`: Context-menu actions reuse core cursor placement and the one shell
  command route instead of holding frontend-owned selection state.
- `desktop-playwright`: Real WebKit proves right-click and keyboard menu workflows
  through observable product effects.
- `shell-acceptance`: The headless desktop acceptance path proves cursor-before-action
  ordering and command dispatch for the new entry point.

## Impact

The change is frontend-heavy. It touches the SolidJS file panel, a focused context-menu
model/component, shell orchestration, CSS tokens/styles, the command-boundary inventory,
desktop acceptance fixtures, Playwright fixtures, and the four capability specs above.
It adds no dependency, command id, binding, core mutation, API shape, or product logic to
the bridge.

No ADR — non-architectural change
