## ADDED Requirements

### Requirement: The shell refresh path distinguishes cursor-only chords
After a successfully executed command, the desktop shell SHALL refresh listing windows as needed for cursor and selection changes, and SHALL NOT treat every executed command as requiring a full workspace snapshot reload. Commands that change path, tabs, or directory contents MUST still reload the workspace snapshot (or equivalent).

#### Scenario: Cursor chord avoids full workspace reload
- **WHEN** a cursor-movement command executes successfully
- **THEN** the shell updates the active panel window without a mandatory full Workspace query

#### Scenario: Parent still reloads workspace
- **WHEN** `nav.parent` executes successfully
- **THEN** the workspace snapshot is refreshed so the path header and totals match the new directory
