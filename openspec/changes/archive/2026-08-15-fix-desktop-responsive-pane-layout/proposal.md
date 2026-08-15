## Why

The desktop shell can become wider than its native window, so opening or
resizing Helm clips the right pane instead of resizing the content. The root
layout must keep every top-level row within the viewport so the existing
pane-local responsive behavior can take effect.

## What Changes

- Make the desktop app's shared layout track shrink to the native viewport.
- Keep the pane row and function-key bar within the visible window at launch
  and after resizing.
- Preserve the two-pane splitter and the existing pane container-query
  behavior at narrow widths.
- Add a focused source regression guard and real-WebKit geometry proof.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `desktop-discoverability`: Clarify that top-level desktop rows remain
  viewport-contained while the window and individual panes resize.

## Impact

The change is limited to `apps/helm-desktop/frontend` presentation CSS and
focused tests. There are no core, frontend API, settings, dependency, CLI, or
TUI changes. The design is direct and has no high-risk surface.

No ADR — non-architectural change
