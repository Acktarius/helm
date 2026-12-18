## ADDED Requirements

### Requirement: Thumbnail view and grid movement chords
The default keymap SHALL bind `Ctrl+Shift+F1` to `view.thumbnails_toggle` (Total Commander's Thumbnails view chord), `Left`/`Right` to `cursor.left`/`cursor.right`, and `Shift+Left`/`Shift+Right` to `select.range_left`/`select.range_right`, covered by the default keymap snapshot.

#### Scenario: Ctrl+Shift+F1 resolves to view.thumbnails_toggle
- **WHEN** `Ctrl+Shift+F1` is resolved against the default keymap
- **THEN** it yields `view.thumbnails_toggle`
