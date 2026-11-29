## ADDED Requirements

### Requirement: User-command and command-bar commands register in the shared command catalog
The command registry SHALL register `user_command.run` (with validated `id` argument), `ui.command_bar_toggle`, `command_bar.insert_name`, `command_bar.insert_path`, and `command_bar.submit`, keeping palette, help, keymap, CLI, desktop, and TUI consistent.

#### Scenario: Registry snapshot includes user-command and command-bar entries
- **WHEN** command registry snapshot tests run
- **THEN** all new user-command and command-bar command IDs appear with documented metadata
