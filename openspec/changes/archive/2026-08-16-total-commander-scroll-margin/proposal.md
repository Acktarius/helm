## Why

The desktop waits until the active row reaches a pane edge before scrolling,
which removes useful context in the direction of travel. Total Commander
starts scrolling four rows earlier, and Helm should match that keyboard-first
behavior in both panes.

## What Changes

- Keep a four-row context margin above and below the core-reported cursor while
  navigating a desktop file pane.
- Collapse the margin safely near listing boundaries and in very short panes.
- Preserve manual scrolling, bounded window fetching, row density, and core
  ownership of cursor state.
- Add focused arithmetic and real-webview regression coverage for downward and
  upward navigation.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `file-panel`: Replace edge-only cursor reveal with a Total Commander-style
  four-row scroll margin.

## Impact

The change is limited to the desktop file-panel windowing helper, its existing
`FilePanel` caller, tests, and the file-panel specification. It changes no Rust,
API, keymap, dependency, or core-state contract. The design is direct and has
no high-risk surface, so a separate long-form design record would add no useful
information.

No ADR — non-architectural change
