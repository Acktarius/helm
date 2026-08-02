## ADDED Requirements

### Requirement: F4 opens the external editor
The default keymap SHALL bind the chord `F4` to the `file.edit` command id so
Total Commander muscle memory opens the configured external editor. `Shift+F4`
MUST remain bound to `file.create` (create-only; no editor launch).

#### Scenario: F4 resolves to file.edit
- **WHEN** the chord `F4` is resolved against the default keymap
- **THEN** the resolution yields command id `file.edit`

#### Scenario: Shift+F4 stays create-only
- **WHEN** the chord `Shift+F4` is resolved against the default keymap
- **THEN** the resolution yields command id `file.create`
