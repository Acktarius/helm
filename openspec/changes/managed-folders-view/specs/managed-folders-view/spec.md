## ADDED Requirements

### Requirement: Desktop and TUI show managed folders

Desktop and TUI SHALL show managed folders grouped as reclaimable, active, blocked, worktrees and caches, with size, kind, age, retention, producer and reasons, through a bounded window over the core report.

#### Scenario: Large root

- **WHEN** a root has thousands of managed folders
- **THEN** the view loads a window of them and pages on scroll

### Requirement: Actions go through shared commands and the queue

Opening, pinning, unpinning, planning, applying and restoring SHALL be command-registry commands shared with `helm-cli`. Apply SHALL show the plan with totals and blocked reasons and SHALL require confirmation; quarantine and restore SHALL appear in Operations with undo.

#### Scenario: Open a folder

- **WHEN** the user presses Enter on a managed folder
- **THEN** the active pane navigates to that folder

#### Scenario: Apply from the view

- **WHEN** the user confirms a plan in the view
- **THEN** the quarantine jobs appear in Operations and can be undone

### Requirement: Settings cannot save invalid configuration

The managed-folders Settings page SHALL validate edits with the core loader and SHALL NOT save a file the loader would reject.

#### Scenario: Overlapping root

- **WHEN** the user adds a root inside an existing root
- **THEN** the page shows the conflict and does not save
