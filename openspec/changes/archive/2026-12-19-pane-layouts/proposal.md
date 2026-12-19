## Why

The pane picker needs a denser list, a layout with readable metadata and a way to spot the largest folders. People who prefer consistent views should keep control of switching.

## What Changes

Add Compact, Tiles and Space usage to the desktop picker. Expose automatic folder layouts in General settings, initially off. Keep the existing thumbnail shortcut.

## Capabilities

### New Capabilities
- `pane-layouts` governs per-tab layouts and optional folder matching.

### Modified Capabilities

## Impact

Core and API own mode, navigation and settings. The CLI drives choices. Desktop draws the views and the TUI retains its list. Reuse the existing local space scan.

## Decision record

No ADR — non-architectural change
