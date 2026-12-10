## Why

White status letters and doubled question marks make changes hard to scan in dense panes. SVN working copies only expose status through a separate dialog.

## What Changes

Show a blue N on new files and folders, color each status symbol, and retain neutral folder counts. Add local SVN pane discovery and row-aligned status to the headless listing.

## Capabilities

### Modified Capabilities

- vcs-git-status-badges
- vcs-svn-changes

## Impact

Core and helm-vcs provide bounded pane data to desktop, TUI and CLI. Existing Git listing fields remain compatible.

## Decision record

[ADR-0189](../../../../docs/adr/0189-publish-local-svn-status-in-pane-windows.md) records how SVN status reaches pane windows.
