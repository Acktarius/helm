## Why

The desktop paints the row under a stationary mouse while keyboard navigation
moves the real cursor to another row. The two simultaneous highlights make the
active file unclear and conflict with Helm's Total Commander-style,
keyboard-first interaction.

## What Changes

- Make mouse hover over a file row visually passive in both desktop panes.
- Keep click-to-cursor, inactive-pane activation, selection, context menus,
  and drag-and-drop behavior unchanged.
- Add regression coverage for the reported hover-then-arrow sequence in the
  real desktop webview.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `file-panel`: Define passive file-row hover and protect keyboard cursor
  clarity while the pointer remains over another row.

## Impact

The change is limited to the desktop file-panel stylesheet, its real-webview
acceptance coverage, and the file-panel specification. It changes no Rust,
generated API, keymap, dependency, or frontend domain-state contract. The
design is direct and has no high-risk surface, so a separate design document
would not add useful information.

No ADR — non-architectural change
