## ADDED Requirements

### Requirement: Alt+F7 binds find files
The default keymap SHALL bind `Alt+F7` to `find.start`. That chord MUST NOT
remain unbound for find once this capability ships, and MUST NOT bind to an
unrelated file-operation command.

#### Scenario: Alt+F7 resolves to find.start
- **WHEN** `Alt+F7` is resolved against the default keymap
- **THEN** the resolution yields `find.start`
