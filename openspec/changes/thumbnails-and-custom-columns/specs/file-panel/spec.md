## ADDED Requirements

### Requirement: File panel renders Thumbnail grid, custom column sets, and Git badges
The file panel SHALL render the tab's core-owned `PaneViewMode` (`Details` or `Thumbnails`), active `ColumnSetId` columns, lazy cell states, and optional local Git branch badge without breaking row-motion budgets, optimistic cursor handling, or windowing boundaries.

#### Scenario: Toggling between Details and Thumbnails preserves cursor and selection
- **WHEN** two files are selected and cursor is on `photo.jpg`, and the user toggles `Ctrl+Shift+F1` twice
- **THEN** both selections and the cursor on `photo.jpg` remain intact in both modes
