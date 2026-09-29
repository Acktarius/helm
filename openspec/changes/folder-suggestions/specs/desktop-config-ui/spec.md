## ADDED Requirements

### Requirement: Folder suggestion settings are editable and truthful
The Config UI SHALL present, next to 8b's recent-folders setting:

- a "Suggest frequently used folders" switch, whose description states that local folder visits are learned on this device only and that turning it off deletes what was learned;
- nested "Include network folders" and "Include removable drives" switches;
- an "Excluded folders" pattern editor with add and remove, inline validation, and a visible count against the 64-pattern limit;
- a "Clear suggestions…" button.

When recent folders are off, the nested controls SHALL be disabled and shown as effectively off. Clear suggestions SHALL ask for confirmation that states the current number of records. Clear and turning suggestions off SHALL report their actual outcome, including any file that could not be deleted. Every control SHALL write through the shared typed settings or command path and SHALL display the stored value afterwards. Settings search SHALL find these controls under suggestions, frequent, history and exclude. The Config diagnostics SHALL list the folder-suggestions store alongside the other stores when it was recovered from corruption, is inactive, or has a pending deletion.

#### Scenario: Turning off reports deletion
- **WHEN** the user turns off Suggest frequently used folders while records exist
- **THEN** the switch shows off as stored, a confirmation states that learned folders were deleted, and the picker no longer shows Suggested

#### Scenario: Clear asks with a count
- **WHEN** the user activates Clear suggestions with 137 records stored
- **THEN** a confirmation states 137 folders; Cancel changes nothing, and Confirm reports 137 cleared

#### Scenario: Invalid exclusion stays in the editor
- **WHEN** the user adds a relative pattern such as `docs/private`
- **THEN** the field shows the typed validation error, the draft text is kept, and the stored list is unchanged

#### Scenario: Diagnostics name a recovered store
- **WHEN** the workspace opened after backing up a corrupt suggestions file
- **THEN** the Config diagnostics list the folder-suggestions store with the reason and backup path
