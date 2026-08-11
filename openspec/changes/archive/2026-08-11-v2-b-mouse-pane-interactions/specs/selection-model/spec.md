## ADDED Requirements

### Requirement: Pointer modifier selection resolves atomically in the active view
The selection model SHALL provide index-addressed commands for toggling one entry and selecting an inclusive cursor-to-target range. Each command MUST resolve entry ids and the listing epoch in one indivisible listing read, adopt that epoch before storing cursor or selection, and reject an out-of-range index without mutation.

A toggle-at-index SHALL preserve every other selection member and move the cursor to the target. A non-additive range SHALL replace selection membership among entries in the active view with the inclusive range while preserving selected entries hidden by a filter; an additive range SHALL add the range. When no cursor is resolvable, the range anchor SHALL be the target itself.

#### Scenario: Ctrl-click semantics toggle one row
- **WHEN** toggle-at-index targets an unselected visible row while other entries are selected
- **THEN** the target becomes selected, the other selections remain, and the cursor moves to the target

#### Scenario: Shift-click semantics replace the visible range
- **WHEN** non-additive range-to-index runs with the cursor on visible row 2 and target row 5
- **THEN** visible rows 2 through 5 are selected, visible rows outside the range are deselected, filtered-out selections remain, and the cursor moves to row 5

#### Scenario: Ctrl+Shift adds a range
- **WHEN** additive range-to-index targets a range disjoint from an existing selection
- **THEN** the inclusive range is added without clearing existing membership

#### Scenario: Range resolution survives a racing rescan
- **WHEN** a rescan commits while a modifier-selection command resolves its target
- **THEN** every stored cursor and selection id belongs to the epoch the tab records, so a subsequent file command can resolve it safely

#### Scenario: Invalid target is non-destructive
- **WHEN** either command names an index outside the active view
- **THEN** it returns a typed error and leaves cursor and selection unchanged
