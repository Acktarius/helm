## Why

Reports and plans are easier to judge when the folders are one keystroke away from a pane. Users of the desktop and terminal UI need the same view the CLI gives, without new key bindings to learn. Plan: [managed-folders-plan](../../../../docs/managed-folders-plan.md), increment 5.

## What Changes

- A **Managed folders** view in desktop and TUI, grouped as reclaimable, active, blocked, worktrees and caches, with size, kind, age, retention, producer and reasons.
- Enter opens the folder in the active pane. Pin, unpin, plan and quarantine run through the command registry and the operation queue; quarantine and restore show in Operations with undo.
- A **Managed folders** Settings section that follows [settings-ux](../../../../docs/settings-ux.md) in full:
  - An empty state that explains the feature in one sentence and offers **Add a managed location**.
  - A guided flow: choose a folder → choose what it holds (Temporary, Scratch, Evidence, Cache, with examples) → choose the retention for that location (suggested per type) → preview what Helm would report there → save. Nothing is cleaned by this flow.
  - Tools listed with plain descriptions and a *detected* mark, turned on with a switch.
  - Plain words throughout (Managed location, Type, Keep for, Folder note, Set aside), technical ids only in a details line.
  - Inline validation with a fix for every error, using the core loader; truthful saving; *Reset to default* per value; values that come from a project or machine file name their source.
  - Every value findable in Settings search by label, synonym and id; keyboard-only operation.
- The TUI gets the same section and flow in terminal form.
- No changes to Total Commander bindings; the view is reached through the command palette and an optional user binding.

## Capabilities

### New Capabilities

- `managed-folders-view`: desktop and TUI view, actions and settings page.

### Modified Capabilities

- `folder-lease`: use the matching managed location's keep time when it overrides the shared default for a folder's type.

## Impact

- `helm-api`: windowed report query reused from `managed-folders-report` (bounded window, no full list in the frontend).
- `helm-desktop` and `helm-tui` views; command-registry entries `managed.*`; Settings page; Playwright and PTY coverage.
- Docs: user guide.

## Decision record

This change is recorded as [ADR-0174](../../../../docs/adr/0174-review-managed-folders-through-shared-operations.md).
