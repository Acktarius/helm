## ADDED Requirements

### Requirement: Alt+Shift+Enter calculates all subfolder sizes
The default keymap SHALL bind `Alt+Shift+Enter` to `select.calculate_all_dir_sizes`, the Total Commander chord for sizing every subfolder of the current panel. `select.clear_dir_sizes` SHALL ship without a default chord. The binding SHALL be covered by the default keymap snapshot.

#### Scenario: Alt+Shift+Enter resolves to the space-usage scan
- **WHEN** `Alt+Shift+Enter` is resolved against the default keymap
- **THEN** it yields `select.calculate_all_dir_sizes`

#### Scenario: Clearing has no default chord
- **WHEN** the default keymap is searched for a binding of `select.clear_dir_sizes`
- **THEN** none is found, and the command is still listed in the command registry
