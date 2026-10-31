## ADDED Requirements

### Requirement: The Favorites picker presents places explicitly
Picker rows for pairs SHALL show the label, both targets with their Left and Right side labels, and each side's preset summary. When a pair row is selected, Enter, a single click and Open SHALL run the default new-tabs activation. The Open menu SHALL also offer Open in current tabs and Open swapped. Each action SHALL name which pane receives which target before it runs.

Single-folder rows with a preset SHALL show a concise summary, for example the sort column and direction, the filter, hidden files and Newest file.

Group sections SHALL offer Open group as tabs with the eligible count. When more than 16 entries are eligible, the action SHALL first ask for confirmation, stating that the first 16 of the eligible count will open.

The footer SHALL offer Add both panes as pair, capturing both panes' active folders at invocation.

Accessible names SHALL announce the record kind, both sides and targets, and the preset summary. No new global chord SHALL be added.

#### Scenario: Pair row states both destinations
- **WHEN** a pair appears in the picker opened from the right pane
- **THEN** the row and its Open menu state which folder opens in the left pane and which in the right, independent of the invoking pane

#### Scenario: Oversized group asks first
- **WHEN** Open group as tabs is chosen for a group with 23 eligible entries
- **THEN** a confirmation states that the first 16 of 23 will open, and cancelling creates no tab

### Requirement: The manager edits pairs and presets with draft protection
The Favorites manager SHALL let the user choose Folder or Pair when adding. It SHALL edit a pair's left and right targets, including an explicit Swap sides edit that changes the stored record. Each target SHALL have a View preset section with these fields:
- Sort: Keep, or a column with a direction
- Filter text
- Hidden files: Keep, Show or Hide
- Cursor: Keep or Newest file

The manager SHALL keep the existing explicit Save and Cancel, dirty-draft protection, revision conflicts and field-local validation. A failed save SHALL keep the draft. The first save that needs a v3 store SHALL succeed like any other save, and user documentation SHALL describe its downgrade consequence.

#### Scenario: Preset edit survives restart
- **WHEN** the user adds a Newest file preset in the manager, saves, and restarts the desktop against the same store
- **THEN** the favorite shows the same preset, and opening it lands on the newest file

#### Scenario: Invalid filter stays in the draft
- **WHEN** a preset filter containing a control character is saved
- **THEN** the filter field shows the typed error, the draft is kept, and no Saved feedback appears

### Requirement: Place outcomes and Undo open are visible and truthful
After a pair or group activation, the desktop SHALL show feedback that names each side or entry that failed, was skipped, is pending connection, or was reused, and SHALL offer Undo open while a receipt exists. A synchronous pair failure SHALL keep the picker open with its query and name the failing side for repair. Remote sides SHALL use the shared connection and recovery surfaces. Undo open feedback SHALL name tabs left in place because they changed.

The native desktop harness SHALL prove pair, group and preset activation. It SHALL assert destination listings, tab strips, sort and filter chrome, cursor and unchanged source selections, and not only feedback text.

#### Scenario: Partial group feedback offers Undo
- **WHEN** a group opens with one missing entry
- **THEN** feedback names the missing entry and its cause, the other tabs are open, and Undo open closes exactly those tabs

#### Scenario: Native acceptance asserts domain state
- **WHEN** the native fixture activates a pair from the toolbar and from the keyboard
- **THEN** it asserts each pane's active tab path, its listing and the unchanged prior tabs and selections
