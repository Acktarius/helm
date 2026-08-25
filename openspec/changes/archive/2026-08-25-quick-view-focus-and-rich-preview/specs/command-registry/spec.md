## ADDED Requirements

### Requirement: file.open_system is a registered command

`file.open_system` SHALL be registered in the command catalog with a
palette-discoverable title ("Open With System Viewer"), a typed argument
schema accepting an optional explicit path, and no default keybinding. It
SHALL be dispatchable through the same workspace command path as every
other command (palette, `helm-cli`, workspace `exec`).

#### Scenario: Palette lists the command

- **WHEN** the command registry is enumerated
- **THEN** `file.open_system` appears with its title and empty default
  binding

#### Scenario: CLI can dispatch it

- **WHEN** `file.open_system` is executed through the headless workspace
  command path
- **THEN** it dispatches like any other command and returns its typed
  result or error
