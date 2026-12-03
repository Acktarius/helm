## ADDED Requirements

### Requirement: External terminal preference persists independently of the dock shell
The settings store SHALL persist `tools.terminal` as one executable path or name, including embedded spaces. Missing or empty values SHALL select automatic resolution. Updating the terminal SHALL preserve the configured editor and dock shell.

#### Scenario: Set and clear the terminal
- **WHEN** a terminal path is saved, reloaded and then cleared through the settings command
- **THEN** the reloaded settings first report the full path and subsequently report automatic selection
