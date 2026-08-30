## ADDED Requirements

### Requirement: Ctrl+Z binds global file undo
The shipped default keymap SHALL bind `Ctrl+Z` to `file.undo`, and the binding
SHALL be snapshot-guarded. Frontends MUST forward the chord to core and MUST
NOT implement undo locally. User and variant layers MAY rebind or mask it
through the existing keymap rules.

#### Scenario: Ctrl+Z resolves through core
- **WHEN** `Ctrl+Z` is resolved against the shipped default keymap
- **THEN** the result is `file.undo`

#### Scenario: User override still wins
- **WHEN** a user keymap layer rebinds or masks `Ctrl+Z`
- **THEN** the composed map follows that user layer instead of forcing global undo
