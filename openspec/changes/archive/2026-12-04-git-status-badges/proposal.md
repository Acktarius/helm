## Why

Git Changes answers "what changed in this worktree", but while browsing folders a developer cannot see which visible files are modified or which folders contain changes. Build output also clutters listings.

## What Changes

- When Git integration is enabled, ordinary local panes inside a worktree show a marker per visible entry: staged, modified, both, untracked, conflicted or ignored. Folders show whether anything below them changed.
- The pane header shows branch (or detached commit), ahead/behind when known, and scan state: pending, current, refreshing, stale or unavailable.
- Ignored entries can be dimmed. Dimming is a separate setting.
- Listing never waits for Git. Markers arrive afterwards and update when the scan refreshes.

This replaces the `git-status-enrichment` capability proposed inside `thumbnails-and-custom-columns`; that change should drop its Git part or consume this one.

## Capabilities

### New Capabilities

- `vcs-git-status-badges`: Per-entry Git markers, folder rollups, header state and ignored dimming in ordinary panes.

## Impact

- `helm-vcs` reuses the Git Changes scan and adds a batched ignore query for the visible directory.
- `helm-core` attaches markers to listing windows and emits an invalidation event; settings gain `vcs.git_dim_ignored`.
- `helm-api` additive optional row field, pane header state and event (snapshot update).
- Desktop and TUI render markers as text, with optional color; `helm-cli ls` shows them.

## Decision record

This change is recorded as ADR-0169 (docs/adr/0169-git-markers-ride-listing-windows-as-optional-late-data.md).
