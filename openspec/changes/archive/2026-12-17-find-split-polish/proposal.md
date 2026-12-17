## Why

Find needs clearer keyboard focus and easier comparison of results without moving its power controls. Eligible name searches should benefit from an available index by default.

## What Changes

- Adopt the approved split preview for field styling, on-demand history and result rows.
- Default missing index settings to Auto. Keep explicit choices, coverage checks and folder fallback.

## Capabilities

### New Capabilities

### Modified Capabilities

- `find-files`: Add a bounded first-match excerpt to result windows.
- `desktop-find`: Input focus, history and visual result hierarchy.
- `settings-store`: New Find default and reset behavior.

## Impact

Desktop, shared settings, CLI and TUI. Existing request shapes and result windows stay intact. This changes the default in ADR 0166.

## Decision record

[ADR-0209](../../../../docs/adr/0209-default-find-to-auto.md) records the Auto default for eligible name searches.
