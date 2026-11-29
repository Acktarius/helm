## ADDED Requirements

### Requirement: Ctrl+B and Ctrl+Shift+B bind Branch View commands
The default keymap SHALL bind `Ctrl+B` to `panel.branch_view_toggle` and `Ctrl+Shift+B` to `panel.branch_view_selected`, matching Total Commander's Branch View chords, covered by the default keymap snapshot.

#### Scenario: Branch View chords resolve in default keymap
- **WHEN** `Ctrl+B` and `Ctrl+Shift+B` are resolved against the default keymap
- **THEN** they yield `panel.branch_view_toggle` and `panel.branch_view_selected`
