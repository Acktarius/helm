## ADDED Requirements

### Requirement: Preview and apply desktop icons
The Appearance section SHALL offer keyboard-accessible file and toolbar selectors, a folder color, native application icons and JSON pack import. A sample SHALL show the draft without changing visible pane icons. Apply SHALL persist changes together and update the window after confirmation. Cancel SHALL discard the draft. Reset SHALL restore the defaults without deleting imported artwork.

#### Scenario: Applying fails
- **WHEN** a settings write fails
- **THEN** the previous live icons remain and the draft and error are visible for retry

#### Scenario: Unsupported pack
- **WHEN** a file exceeds 32 KiB or contains invalid geometry
- **THEN** import shows a correction and leaves the previous pack in place
