## ADDED Requirements

### Requirement: Rows drag the chosen set to the opposite pane
The desktop file panel SHALL expose each rendered file or directory row as an in-app drag source and the opposite pane as the only valid drop target. A valid drop SHALL target the destination pane's current active directory. It MUST NOT treat a hovered child directory as a nested destination, accept an external drag, or submit work for a same-pane drop.

The drag SHALL use the existing chosen-set rule: a non-empty core selection takes precedence; otherwise the dragged row is used after its current view index is resolved by core. Default and Ctrl-modified drops SHALL copy, Shift-modified drops SHALL move, and Ctrl SHALL win when both modifiers are held.

#### Scenario: Unselected state copies the dragged row
- **WHEN** the selection is empty and a rendered row is dragged to the opposite pane without Shift
- **THEN** the row is resolved through core and `file.copy` targets the destination pane's current directory

#### Scenario: Existing selection remains the chosen set
- **WHEN** one or more entries are selected and any rendered row is dragged to the opposite pane
- **THEN** the existing selected set is submitted through the same selection-or-cursor rule used by F5/F6

#### Scenario: Shift changes the operation to move
- **WHEN** a valid cross-pane drop ends with Shift held and Ctrl not held
- **THEN** `file.move` is submitted instead of `file.copy`

#### Scenario: Invalid sources and targets do no work
- **WHEN** a drag is external, malformed, or dropped in its source pane
- **THEN** no file-operation job is submitted

### Requirement: Drag feedback is truthful and temporary
During an accepted in-app drag, the destination pane SHALL visibly identify itself and the current Copy or Move effect using existing theme tokens without moving the pane or row layout. The feedback SHALL clear after drop, cancellation, drag end, refusal, or failure. The desktop SHALL keep F5/F6 as the keyboard-equivalent copy/move path.

#### Scenario: Modifier feedback matches the committed command
- **WHEN** the pointer enters or changes modifiers over a valid destination pane
- **THEN** the pane identifies the destination and displays the same Copy or Move effect that a drop would submit

#### Scenario: Feedback clears on every terminal path
- **WHEN** a drag ends by success, cancellation, refusal, or error
- **THEN** neither pane remains marked as a drag destination

