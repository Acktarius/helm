## ADDED Requirements

### Requirement: F3 opens the internal viewer
The default keymap SHALL bind the chord `F3` to the `view.open` command id so
Total Commander muscle memory opens the internal viewer.

#### Scenario: F3 resolves to view.open
- **WHEN** the chord `F3` is resolved against the default keymap
- **THEN** the resolution yields command id `view.open`
