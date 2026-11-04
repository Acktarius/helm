## ADDED Requirements

### Requirement: The TUI presents Suggested destinations and suggestion controls
`helm-tui` SHALL resolve `HELM_FOLDER_SUGGESTIONS_FILE` or the core default suggestions path, and SHALL attach the store to its in-process workspace. A missing, corrupt, newer-version or undeletable store SHALL NOT prevent browsing, and SHALL remain available as a typed startup diagnostic.

The terminal Favorites & folders picker from order 9 SHALL render the core Suggested section, filter and badge in the same order and with the same bounds as the desktop. Forget suggestion, Never suggest this folder and Add to favorites SHALL be available through the picker's row-action surface with visible hints, and SHALL reserve no global chord. The terminal Settings view SHALL expose the suggestion switch, the include switches, the exclusion list and Clear suggestions with confirmation, all through shared typed paths. The real TUI binary SHALL prove these workflows with persisted-file assertions.

#### Scenario: Suggested survives a TUI restart
- **WHEN** the TUI visits folders with an isolated suggestions file, exits, restarts and opens the picker
- **THEN** the Suggested section lists those folders in core rank order after the favorites

#### Scenario: Corrupt store preserves browse
- **WHEN** the TUI opens with a malformed suggestions file
- **THEN** panes remain usable, the backup file exists, and the startup diagnostic names the recovery

#### Scenario: Forget from the terminal picker
- **WHEN** Forget suggestion is chosen on a Suggested row in the PTY acceptance loop
- **THEN** the row disappears and a fresh load of the suggestions file lacks that folder
