## ADDED Requirements

### Requirement: Recent folders setting states that recents are kept on this device
The Config UI's recent-folders switch SHALL state in its description that recently visited local folders are kept on this device across restarts, that network and removable folders follow the existing include switches and exclusions, and that turning it off or using Clear recent folders deletes what was kept. Turning it off and Clear recent folders SHALL report their actual outcome, including any file that could not be deleted. Settings search SHALL find the switch under recent, history and folders. The Config diagnostics SHALL list the recent-folders store alongside the other stores when it was recovered from corruption, is a newer version left untouched, or has a pending deletion.

#### Scenario: Description explains persistence
- **WHEN** the user opens the navigation settings
- **THEN** the recent-folders switch's description states that recent local folders are kept on this device and that turning it off deletes them

#### Scenario: Turning off reports deletion
- **WHEN** the user turns the recent-folders switch off while recents are stored
- **THEN** the switch shows off as stored and a confirmation states that kept recent folders were deleted, or names the file that could not be deleted

#### Scenario: Recovered store appears in diagnostics
- **WHEN** the recent-folders file was moved aside as damaged at startup
- **THEN** Config diagnostics list the recent-folders store as recovered
