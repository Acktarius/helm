## ADDED Requirements

### Requirement: The TUI pane renders the parent entry as navigation
The terminal pane SHALL render the parent entry that core emits as the first
row of a non-root directory, with an up-arrow marker, `..` as its name, empty
Ext, Size and Modified cells and no mark. It SHALL identify the entry by the
wire flag, never by its name. The cursor SHALL be able to rest on it, and
activating it SHALL perform the same operation as `nav.parent`. It SHALL NOT be
markable, SHALL NOT count in the pane's item or selected-size totals, and SHALL
NOT be a target of any file operation.

#### Scenario: Enter on the parent entry goes up one level
- **WHEN** the cursor is on the parent entry in the terminal pane and the user presses Enter
- **THEN** the pane navigates to the parent directory, identically to invoking `nav.parent`

#### Scenario: Marking skips it
- **WHEN** the user marks all entries in a non-root directory
- **THEN** every content entry is marked, the parent entry is not, and the totals count content entries only
