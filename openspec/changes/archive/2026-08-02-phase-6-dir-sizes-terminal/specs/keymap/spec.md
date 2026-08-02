## ADDED Requirements

### Requirement: F9 opens a terminal in the pane directory
The default keymap SHALL bind the chord `F9` to the `shell.open_terminal`
command id. The chord `Space` SHALL remain bound to `select.toggle_size`.

#### Scenario: F9 resolves to shell.open_terminal
- **WHEN** the chord `F9` is resolved against the default keymap
- **THEN** the resolution yields command id `shell.open_terminal`

#### Scenario: Space remains select.toggle_size
- **WHEN** the chord `Space` is resolved against the default keymap
- **THEN** the resolution yields command id `select.toggle_size`
