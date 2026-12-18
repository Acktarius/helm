## Why

Large comparisons stop at 125,000 entries per side. Paging through 32 observations at a time also hides differences and issues outside the current page.

## What Changes

Remove the default entry cutoff, keep optional scan bounds, index filtered windows in core and scroll continuously in the desktop sync dialog.

## Capabilities

### Modified Capabilities

- `directory-sync` supports larger comparisons and filtered random access.

## Impact

Core, API v2, generated desktop bindings, CLI, TUI and desktop. Approval still covers the full comparison.

## Decision record

This change is recorded as [ADR-0210](../../../../docs/adr/0210-filter-sync-results-before-windowing.md).
