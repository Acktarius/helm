## Why

Reports and plans are easier to judge when the folders are one keystroke away from a pane. Users of the desktop and terminal UI need the same view the CLI gives, without new key bindings to learn. Plan: [managed-folders-plan](../../../docs/managed-folders-plan.md), increment 5.

## What Changes

- A **Managed folders** view in desktop and TUI, grouped as reclaimable, active, blocked, worktrees and caches, with size, kind, age, retention, producer and reasons.
- Enter opens the folder in the active pane. Pin, unpin, plan and quarantine run through the command registry and the operation queue; quarantine and restore show in Operations with undo.
- A Settings page edits roots, kinds and active profiles in `managed.toml` with the same validation as the loader.
- No changes to Total Commander bindings; the view is reached through the command palette and an optional user binding.

## Capabilities

### New Capabilities

- `managed-folders-view`: desktop and TUI view, actions and settings page.

## Impact

- `helm-api`: windowed report query reused from `managed-folders-report` (bounded window, no full list in the frontend).
- `helm-desktop` and `helm-tui` views; command-registry entries `managed.*`; Settings page; Playwright and PTY coverage.
- Docs: user guide.
