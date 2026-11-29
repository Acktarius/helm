## ADDED Requirements

### Requirement: Pane-scoped Ctrl+Enter and Ctrl+Shift+Enter bind command-bar insertion when enabled
When the command bar is enabled in a file pane, `Ctrl+Enter` SHALL map to `command_bar.insert_name` and `Ctrl+Shift+Enter` SHALL map to `command_bar.insert_path` without overriding local modal/picker bindings such as the Favorites picker. User keybindings in `keymap.toml` SHALL support binding chords to `user_command.run` with `{ id = "<command-id>" }`.

#### Scenario: Keymap binds a chord to a user command by ID
- **WHEN** `keymap.toml` binds `Ctrl+Alt+G` to `user_command.run` with `args = { id = "open-git-gui" }`
- **THEN** keymap resolution returns `user_command.run` with that validated `id`
