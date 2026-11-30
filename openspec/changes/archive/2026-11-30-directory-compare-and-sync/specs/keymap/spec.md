## ADDED Requirements

### Requirement: Shift+F2 binds in-pane directory comparison
The default keymap SHALL bind `Shift+F2` to `panel.compare_dirs`, matching Total Commander's Compare Directories chord, covered by the default keymap snapshot.

#### Scenario: Shift+F2 resolves to panel.compare_dirs
- **WHEN** `Shift+F2` is resolved against the default keymap
- **THEN** it yields `panel.compare_dirs`
