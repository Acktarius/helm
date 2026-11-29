## ADDED Requirements

### Requirement: Daily TC ergonomics chords ship in the default keymap
The default keymap SHALL bind `Alt+Shift+Enter` to `select.calculate_all_dir_sizes`, `Ctrl+Equal` to `nav.match_other_pane`, `Alt+Num +` to `select.same_extension`, `Alt+Num -` to `select.deselect_same_extension`, and `Num /` to `select.restore_previous`. All five chords SHALL be covered by the default keymap snapshot.

#### Scenario: Ergonomics chords resolve to registered commands
- **WHEN** `Alt+Shift+Enter`, `Ctrl+Equal`, `Alt+Num +`, `Alt+Num -`, and `Num /` are resolved against the default keymap
- **THEN** each resolves to its corresponding registered command id without unrecognized chord errors

## MODIFIED Requirements

### Requirement: Shift+F4 binds create file
The default keymap SHALL bind `Shift+F4` to `file.create`. That chord MUST NOT bind to a permanent-delete command; optional post-create editor launch SHALL be controlled by `file.create` arguments and settings rather than rebinding `Shift+F4`.

#### Scenario: Shift+F4 resolves to create
- **WHEN** `Shift+F4` is resolved against the default map
- **THEN** it yields `file.create`
