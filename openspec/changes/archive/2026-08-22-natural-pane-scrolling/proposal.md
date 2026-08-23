## Why

The desktop pane currently forces the active row between directional four-row anchors, so a one-row reversal can move the viewport several rows in the opposite direction. Navigation should feel like a stable file list: the row moves naturally, the viewport follows only near an edge, and reversing does not twitch the page.

## What Changes

- Replace directional four-row anchoring with a symmetric one-row safe edge and minimum scroll movement.
- Keep the viewport fixed while the core cursor remains inside that safe region, including on direction reversal.
- Keep keyboard following immediate rather than animated so rapid or held input cannot outrun the active row.
- Preserve native manual scrolling, bounded virtual-list queries, listing-bound clamps, and core ownership of cursor state.
- Replace the existing directional real-WebKit assertions with rapid-navigation and reversal checks for stable, one-row viewport movement.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `file-panel`: Replace directional four-row cursor anchoring with natural minimum-movement scrolling at a one-row safe edge.

## Impact

The change is limited to the desktop file-panel cursor projection decision, shared scroll arithmetic, focused frontend tests, the existing real-WebKit regression, and the file-panel specification. It changes no API shape, keymap, dependency, Rust core cursor model, or row styling. The design is localized and has no separate architectural effect.

No ADR — non-architectural change
