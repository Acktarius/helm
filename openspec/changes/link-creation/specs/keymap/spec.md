## ADDED Requirements

### Requirement: Ctrl+Shift+F5 binds create link
The default keymap SHALL bind `Ctrl+Shift+F5` to `file.create_link`, matching Total Commander's link-creation chord. The binding SHALL be covered by the default keymap snapshot. The terminal variant SHALL NOT add `Ctrl+X` prefix sequences for link creation, because they would shadow the existing `Ctrl+X` bindings.

#### Scenario: Ctrl+Shift+F5 resolves to create link
- **WHEN** `Ctrl+Shift+F5` is resolved against the default keymap
- **THEN** it yields `file.create_link`

#### Scenario: Ctrl+X keeps its existing meaning in the terminal variant
- **WHEN** `Ctrl+X` is resolved against the terminal keymap variant
- **THEN** it resolves as before this change and is not a prefix for a link command
