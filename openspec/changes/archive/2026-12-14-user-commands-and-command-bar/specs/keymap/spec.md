## ADDED Requirements

### Requirement: Keymap bindings support validated user_command.run IDs
User keybindings in `keymap.toml` SHALL support binding chords to `user_command.run` with `{ id = "<command-id>" }`, validating the command ID format through `binding_args_schema` at load time without colliding with existing default or Command Dock chords.

#### Scenario: Keymap binds a chord to a user command by ID
- **WHEN** `keymap.toml` binds `Ctrl+Alt+G` to `user_command.run` with `args = { id = "open-git-gui" }`
- **THEN** keymap resolution returns `user_command.run` with that validated `id`
