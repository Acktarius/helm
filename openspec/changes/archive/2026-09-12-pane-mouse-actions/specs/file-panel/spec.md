## ADDED Requirements

### Requirement: Pane background clicks have explicit scope

A plain left-click on pane background SHALL activate the pane, clear marks through core and retain a valid current row. While a pane shows find results the clear is a no-op, as it is for every other selection command there, so the click activates the pane and leaves marks alone. Empty panes SHALL remain keyboard-focusable. Background right-click SHALL activate the pane and open a captured current-folder menu without changing marks. The menu SHALL offer Paste, New folder, New file, Refresh, Sort and folder Properties through existing commands, disabling unavailable actions with a reason. Folder actions SHALL NOT accidentally use marked files, and stale folder contexts SHALL refuse rather than redirect.

#### Scenario: Blank left-click clears only marks
- **WHEN** the user left-clicks blank space in a pane containing marked files
- **THEN** that pane becomes active, marks clear and its existing valid cursor remains

#### Scenario: Background menu targets the folder
- **WHEN** files are marked and background Properties is chosen
- **THEN** the captured current folder is the Properties target while marks remain

#### Scenario: Empty pane supports creation
- **WHEN** an empty pane’s background menu opens
- **THEN** available creation/Paste/Refresh actions remain reachable and keyboard focus is valid

### Requirement: Viewport resizing preserves a previously visible current row

When resize would hide a previously visible current row, the panel SHALL reveal it with minimum movement under the existing safe-region policy and recompute viewport capacity before the next page command. A cursor intentionally offscreen through manual scrolling SHALL NOT cause a resize to snap back to it. Ordinary manual wheel scrolling SHALL retain its position with an unchanged cursor, and scrolling an inactive pane SHALL NOT change the active keyboard pane. Window requests SHALL remain bounded.

#### Scenario: Shrinking a large pane retains its current row
- **WHEN** item 10,000 is visible at 1280×800 and the window shrinks to 1024×640
- **THEN** item 10,000 remains visible and the next PageUp uses the new capacity

#### Scenario: Manual scrolling stays independent
- **WHEN** the user scrolls the inactive pane away from its current row and resizes
- **THEN** its manual position is clamped as necessary without snapping to the offscreen cursor or stealing keyboard focus

#### Scenario: Small and empty pages remain valid
- **WHEN** PageUp/PageDown run after a resize in a short or empty directory
- **THEN** movement clamps without an invalid cursor or oversized listing request

## MODIFIED Requirements

### Requirement: Rows drag the chosen set to the opposite pane
The desktop file panel SHALL expose each rendered file or directory row as an in-app drag source and the opposite pane as a valid drop target. A valid internal drop SHALL target a hovered real child directory, or the destination pane's current active directory over background or an ordinary file. A synthetic parent row SHALL refuse the drop. The captured destination SHALL be validated against its listing/session and current target identity before submission; stale or replaced targets SHALL refuse rather than redirect to the pane root. Internal same-pane drops SHALL NOT submit work. External OS file imports and native exports SHALL follow the `file-interchange` capability.

The internal drag SHALL use the existing chosen-set rule: a non-empty core selection takes precedence; otherwise the dragged row is used after its current view index is resolved by core. Default and Ctrl-modified internal drops SHALL copy, Shift-modified drops SHALL move, and Ctrl SHALL win when both modifiers are held.

#### Scenario: Unselected state copies the dragged row
- **WHEN** the selection is empty and a rendered row is dragged to the opposite pane without Shift
- **THEN** the row is resolved through core and `file.copy` targets the highlighted child directory or pane directory according to the drop position

#### Scenario: Existing selection remains the chosen set
- **WHEN** one or more entries are selected and any rendered row is dragged to the opposite pane
- **THEN** the existing selected set is submitted through the same selection-or-cursor rule used by F5/F6

#### Scenario: Shift changes the operation to move
- **WHEN** a valid cross-pane drop ends with Shift held and Ctrl not held
- **THEN** `file.move` is submitted instead of `file.copy`

#### Scenario: Invalid sources and targets do no work
- **WHEN** an internal drag is malformed or dropped in its source pane, or an external drag fails file-interchange validation
- **THEN** no file-operation job is submitted

#### Scenario: Hovered child is the actual destination
- **WHEN** new.txt is dropped over the opposite pane’s child directory
- **THEN** the queued result is destination/child/new.txt rather than destination/new.txt

#### Scenario: Replaced destination does no work
- **WHEN** the highlighted child directory is replaced or its pane navigates before drop acceptance
- **THEN** the drop refuses and no fallback transfer to the pane root is submitted

### Requirement: Drag feedback is truthful and temporary
During an accepted in-app drag, the destination pane SHALL visibly identify the exact child directory or pane directory being targeted and the current Copy or Move effect using existing theme tokens without moving the pane or row layout. The feedback SHALL clear after drop, cancellation, drag end, refusal, or failure. The desktop SHALL keep F5/F6 as the keyboard-equivalent copy/move path.

#### Scenario: Modifier feedback matches the committed command
- **WHEN** the pointer enters or changes modifiers over a valid destination pane
- **THEN** the pane highlights the actual child directory or pane directory and displays the same Copy or Move effect that a drop would submit

#### Scenario: Feedback clears on every terminal path
- **WHEN** a drag ends by success, cancellation, refusal, or error
- **THEN** neither pane remains marked as a drag destination
