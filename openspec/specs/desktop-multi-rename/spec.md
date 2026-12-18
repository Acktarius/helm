# desktop-multi-rename Specification

## Purpose
Help desktop users build and review a batch of new names, resolve conflicts before changing files, and undo the completed rename when the global undo slot is available.

## Requirements

### Requirement: Ctrl+M opens the multi-rename dialog with live preview
Executing `file.multi_rename.preview`'s chord SHALL open a dialog over the current
selection showing rule inputs (rename mask, search, replace, a Regex toggle, counter
start/step/width, case) and a scrollable `Old name | New name | Status` preview table.
Token pills for `[N]`, `[E]` and `[C]` SHALL insert their token at the mask's caret.
Every rule edit SHALL dispatch a fresh preview and re-query the rows; each row SHALL
show its status (ok, unchanged, collision, invalid) with distinct token-based styling.
When core refuses the rules (an invalid regular expression) the dialog SHALL show the
reason inline and clear the stale rows so Apply stays unavailable. The dialog SHALL
register in the overlay suppression set.

#### Scenario: Editing rules refreshes the preview
- **WHEN** the user changes the search or counter fields
- **THEN** a new preview is dispatched and the rows re-render with per-row before→after names and statuses from a fresh query

#### Scenario: Collisions are visible before apply
- **WHEN** two sources map to the same destination
- **THEN** the affected rows render in the collision state and the dialog says why apply is unavailable

### Requirement: Apply is gated on a clean preview and core stays authoritative
The Apply action SHALL be disabled while any row is collision or invalid. Apply SHALL
dispatch `file.multi_rename.apply` and then reflect job progress through the existing
jobs surface; core's own refusal on a dirty preview remains the authority — the UI gate
is a courtesy, not the enforcement.

#### Scenario: Apply runs the one-job rename
- **WHEN** the preview is clean and the user activates Apply
- **THEN** the apply command is dispatched, the job's progress is visible, and a fresh listing query shows the renamed entries when it completes

### Requirement: Undo is offered honestly
The dialog SHALL enable Undo only when the global undo query reports a ready
slot whose source job id matches the dialog's completed apply job. The action
SHALL dispatch `file.undo`. If another action replaced the slot, the dialog
SHALL disable Undo and explain that a newer action replaced it. After a
successful undo the dialog SHALL reflect that the slot is spent.

#### Scenario: Undo before completion is unavailable
- **WHEN** an apply job is still running
- **THEN** Undo is disabled and the dialog explains it becomes available when the job completes

#### Scenario: Single-shot global undo
- **WHEN** the dialog's completed apply owns the global slot and the user activates Undo
- **THEN** `file.undo` is dispatched, a fresh listing query shows the original names, and Undo is disabled thereafter

#### Scenario: Dialog never undoes a newer action
- **WHEN** another file job replaces the dialog's apply job in the global slot
- **THEN** the dialog disables its Undo control and dispatches no command from that control

### Requirement: Desktop multi-rename dialog exposes presets, token hints, and external-editor round-trip
The desktop Multi-Rename dialog SHALL provide controls to load, save, and delete named presets, insert documented date/slice/parent/EXIF tokens into the mask input, and launch/reload the external-editor bulk-name workflow while displaying live preview validation and collision states.

#### Scenario: Loading a saved preset updates live preview in the dialog
- **WHEN** a user selects a saved preset in the desktop Multi-Rename dialog
- **THEN** all rule inputs populate from core and the live preview table updates without writing to disk

### Requirement: Pattern-first multi-rename review

Ctrl+M SHALL focus the name pattern with the current names unchanged. The dialog SHALL expose folder, modified date, name, extension and counter insertion, a date format chooser, sequence examples, counter fields, case, optional find and replace with regex, reset, presets and the existing editor round-trip. The preview SHALL have space to compare names, highlight changes and show counts for all, changed and problematic rows. Individual destinations SHALL be editable and revalidated in the complete selection through core.

#### Scenario: Make a numbered series
- **WHEN** a user inserts a folder, modified date and counter and adjusts digits
- **THEN** the example sequence and live preview reflect the rules, with a choice of date formats and a count on the rename action

#### Scenario: Correct filtered issues
- **WHEN** a user filters to issues and corrects one name
- **THEN** the correction addresses its original row, other names continue following rules, and rename stays blocked until the full preview is valid

#### Scenario: Narrow window
- **WHEN** the dialog cannot fit the side-by-side layout
- **THEN** rules and results remain accessible with the same draft and actions
