## ADDED Requirements

### Requirement: Alt+F5 binds pack
The default keymap SHALL bind `Alt+F5` to `file.pack`. That chord MUST NOT bind to `file.copy`.

#### Scenario: Alt+F5 resolves to pack
- **WHEN** `Alt+F5` is resolved against the default map
- **THEN** it yields `file.pack`

#### Scenario: F5 remains copy
- **WHEN** `F5` is resolved against the default map
- **THEN** it yields `file.copy`
