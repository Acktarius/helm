## ADDED Requirements

### Requirement: Command dock chords ship in the default keymap
The default keymap SHALL bind `Ctrl+`` ` to `cmdline.focus`, `Ctrl+E` to
`cmdline.recall_previous`, `Ctrl+Enter` to `cmdline.insert_name`,
`Ctrl+Shift+Enter` to `cmdline.insert_path`, and `Alt+F8` to
`cmdline.history_open`. `Ctrl+X` SHALL remain file Cut in the pane. The dock's
in-line editing keys (Up, Down, Tab, Enter, Shift+Enter, Esc, and Ctrl+E /
Ctrl+X history walking while the dock has focus) are editable-target keys and
SHALL NOT reach pane bindings. The default-bindings snapshot SHALL be updated in
the same change.

#### Scenario: Ctrl+Enter resolves to insert name
- **WHEN** core resolves `Ctrl+Enter` with the default keymap in pane scope
- **THEN** it resolves to `cmdline.insert_name`

#### Scenario: Ctrl+X still cuts files
- **WHEN** core resolves `Ctrl+X` with the default keymap in pane scope
- **THEN** it resolves to the existing file cut command

### Requirement: The terminal variant reaches the dock
The terminal keymap variant SHALL bind `Ctrl+O` to `cmdline.focus` in pane
scope, because many terminals cannot deliver `Ctrl+`` `. Insert commands whose
chords a terminal cannot distinguish SHALL stay reachable from the Commands
palette. Picker-scoped `Ctrl+O` bindings SHALL keep their meaning inside
pickers.

#### Scenario: Ctrl+O focuses the dock in the TUI
- **WHEN** core resolves `Ctrl+O` with the terminal variant in pane scope
- **THEN** it resolves to `cmdline.focus`

### Requirement: vanilla-tc maps Ctrl+P to insert the pane folder
The `vanilla-tc` preset SHALL bind `Ctrl+P` to `cmdline.insert_dir`, restoring
TC's "copy path to command line". `file.copy_path` SHALL remain available from
the palette and context menu.

#### Scenario: vanilla-tc Ctrl+P inserts the folder
- **WHEN** core resolves `Ctrl+P` with the `vanilla-tc` preset in pane scope
- **THEN** it resolves to `cmdline.insert_dir`
