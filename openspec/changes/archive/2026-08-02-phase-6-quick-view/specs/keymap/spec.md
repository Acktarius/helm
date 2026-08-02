## ADDED Requirements

### Requirement: Ctrl+Q toggles quick view
The default keymap SHALL bind the chord `Ctrl+Q` to the `view.quick_toggle`
command id so Total Commander muscle memory toggles the inactive-pane quick
view.

#### Scenario: Ctrl+Q resolves to view.quick_toggle
- **WHEN** the chord `Ctrl+Q` is resolved against the default keymap
- **THEN** the resolution yields command id `view.quick_toggle`
