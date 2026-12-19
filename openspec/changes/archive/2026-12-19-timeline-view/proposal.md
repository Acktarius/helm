## Why

Finding recent files is easier when neighboring entries share a clear date label and both panes remain available for file operations.

## What Changes

Add Timeline to the folder view picker and command registry. Order files by modification time with local calendar labels. Restore the underlying order when leaving Timeline.

## Capabilities

### New Capabilities

### Modified Capabilities

- `pane-layouts` gains a chronological layout with bounded date groups.

## Impact

The listing engine owns ordering. The API and CLI expose the visible groups. Desktop renders them and the terminal keeps its ordinary list. No new dependencies or automatic folder rules.

## Decision record

No ADR — non-architectural change
