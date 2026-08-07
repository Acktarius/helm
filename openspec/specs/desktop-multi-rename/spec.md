# desktop-multi-rename Specification

## Purpose
TBD - created by archiving change phase-7-iii-deferred-chrome. Update Purpose after archive.
## Requirements
### Requirement: Ctrl+M opens the multi-rename dialog with live preview
Executing `file.multi_rename.preview`'s chord SHALL open a dialog over the current
selection showing rule inputs (search, replace, counter start/step/width, case) and a
before→after preview list. Every rule edit SHALL dispatch a fresh preview and re-query
the rows; each row SHALL show its status (ok, unchanged, collision, invalid) with
distinct token-based styling. The dialog SHALL register in the overlay suppression set.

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
The dialog SHALL enable Undo only when the queried undo status reports an armed slot
whose apply job has completed, and Undo SHALL dispatch `file.multi_rename.undo`. After a
successful undo the dialog SHALL reflect that the slot is spent.

#### Scenario: Undo before completion is unavailable
- **WHEN** an apply job is still running
- **THEN** Undo is disabled and the dialog explains it becomes available when the job completes

#### Scenario: Single-shot undo
- **WHEN** the user activates Undo after a completed apply
- **THEN** the undo command is dispatched, a fresh listing query shows the original names, and Undo is disabled thereafter

