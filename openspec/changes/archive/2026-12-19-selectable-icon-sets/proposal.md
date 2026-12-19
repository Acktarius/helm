## Why

Users want consistent, scalable artwork across file layouts and independent control of toolbar and file styling.

## What Changes

Offer Outline by default, Prism, Solid and System. Add a live sample, a folder tint, a native application icon switch and a bounded import format for custom file artwork.

## Capabilities

### Modified Capabilities

- `desktop-theming` allows independent icon preferences and previews.
- `file-panel` selects art for listing rows and large fallback icons.
- `desktop-config-ui` previews and applies the changes.
- `settings-store` validates and persists independent choices.

## Impact

Core settings, API snapshot, CLI, desktop rendering and documentation. No new dependencies or listing work.

## Decision record

This change is recorded as [ADR-0213](../../../../docs/adr/0213-selectable-icon-sets-and-geometry-only-imports.md).
