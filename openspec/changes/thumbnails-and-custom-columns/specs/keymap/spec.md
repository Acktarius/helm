## ADDED Requirements

### Requirement: Ctrl+Shift+F1 binds thumbnail view toggle
The default keymap SHALL bind `Ctrl+Shift+F1` to `view.thumbnails_toggle`, matching Total Commander's Thumbnails view chord, covered by the default keymap snapshot.

#### Scenario: Ctrl+Shift+F1 resolves to view.thumbnails_toggle
- **WHEN** `Ctrl+Shift+F1` is resolved against the default keymap
- **THEN** it yields `view.thumbnails_toggle`
