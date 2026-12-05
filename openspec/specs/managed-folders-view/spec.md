# managed-folders-view Specification

## Purpose
Let desktop and terminal users inspect managed folders, set location policies, review cleanup plans, and undo moves through shared Helm operations.

## Requirements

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

### Requirement: Settings guide a first-time user

When no managed location is configured, the Settings section SHALL explain the feature in one sentence and offer a guided flow that asks for a folder, what it holds and how long to keep things, with suggested values, and SHALL show a preview of what Helm would report there before saving. The flow SHALL NOT clean anything.

#### Scenario: First location

- **WHEN** a user with no configuration completes the guided flow using only the keyboard
- **THEN** the location is saved, the preview matched what the report then shows, and no folder was moved

#### Scenario: Another location of the same type

- **WHEN** a user adds a location whose type already has a configured location and chooses a different retention
- **THEN** the preview and saved report use the new retention for the new location and the existing location keeps its retention

### Requirement: Settings use plain words and shared descriptions

The Settings section SHALL use the plain vocabulary from the settings UX rules and the labels and descriptions from the core description records, show technical ids only as details, show which file a value came from when it is not the user's own file, and offer reset to default for each value. Every value SHALL be findable in Settings search by label, synonym and id.

#### Scenario: Search by plain word

- **WHEN** the user searches Settings for "keep"
- **THEN** the results include the retention values of managed folders

#### Scenario: Value from a project file

- **WHEN** core reports a retention value with a project's `.helm/managed.toml` as its source
- **THEN** Settings shows that file as the source

### Requirement: Settings cannot save invalid configuration

The managed-folders Settings page SHALL validate edits with the core loader and SHALL NOT save a file the loader would reject.

#### Scenario: Overlapping root

- **WHEN** the user adds a root inside an existing root
- **THEN** the page shows the conflict with a fix and does not save
