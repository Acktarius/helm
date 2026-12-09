## ADDED Requirements

### Requirement: Ctrl+Y and Ctrl+Shift+Z bind global file redo
The default keymap SHALL bind `Ctrl+Y` and `Ctrl+Shift+Z` to `file.redo`, covered by the default keymap snapshot.

#### Scenario: Redo chords resolve in default keymap
- **WHEN** `Ctrl+Y` and `Ctrl+Shift+Z` are resolved against the default keymap
- **THEN** both resolve to `file.redo`
