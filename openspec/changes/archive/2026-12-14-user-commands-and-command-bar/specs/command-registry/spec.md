## ADDED Requirements

### Requirement: User-command execution registers in the shared command catalog
The command registry SHALL register `user_command.run` (with validated `{ id }` binding arguments and no default key chord), keeping palette, help, keymap, CLI, desktop, and TUI consistent.

#### Scenario: Registry snapshot includes user_command.run
- **WHEN** command registry snapshot tests run
- **THEN** `user_command.run` appears with documented metadata, binding argument schema, and empty default bindings
