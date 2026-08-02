## ADDED Requirements

### Requirement: shell.open_terminal is registered
The command registry SHALL register `shell.open_terminal` as an executable
command that opens a platform terminal in the active pane directory (local OS
path via `to_os_path`, refuse non-local with typed error).

#### Scenario: shell.open_terminal is listed and dispatchable
- **WHEN** the command catalog is queried
- **THEN** `shell.open_terminal` is present and can be executed through the
  workspace dispatch path
