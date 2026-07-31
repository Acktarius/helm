## MODIFIED Requirements

### Requirement: Total Commander default map ships as the default
The shipped default keymap SHALL implement the Total Commander bindings for the navigation and selection commands, together with the documented deviations for quick filter and the command palette.

It SHALL additionally bind the file operations the engine backs, at the chords `ARCHITECTURE.md` §7.1 names: `F5` copy, `F6` move, `Shift+F6` rename in place, `F7` new directory, `Shift+F4` create new file, and `Shift+Delete` permanent delete.

The permanent-delete chord SHALL be spelled `Shift+Delete`. §7.1 writes it informally as `Shift+Del`, and the chord grammar names that key `Delete`; the short form is rejected as an unrecognised key name and the binding would fail to load rather than fail loudly.

#### Scenario: TC navigation bindings resolve
- **WHEN** `Tab`, `Enter`, `Backspace`, `Ctrl+PgUp`, `Ctrl+PgDn`, `Ctrl+R`, `Ctrl+U`, `Ctrl+T`, and `Ctrl+W` are resolved against the default map
- **THEN** each yields its corresponding Total Commander command

#### Scenario: TC selection bindings resolve
- **WHEN** `Insert`, `Space`, `Ctrl+A`, and the numeric pad select, deselect, and invert chords are resolved
- **THEN** each yields its corresponding selection command

#### Scenario: TC file operation bindings resolve
- **WHEN** `F5`, `F6`, `Shift+F6`, `F7`, `Shift+F4`, and `Shift+Delete` are resolved against the default map
- **THEN** each yields its corresponding file operation command

#### Scenario: The default map loads without an unrecognised chord
- **WHEN** the shipped default keymap is loaded
- **THEN** every chord in it parses, and no binding is silently dropped

## ADDED Requirements

### Requirement: Shift+F4 binds create file
The default keymap SHALL bind `Shift+F4` to `file.create`. That chord MUST NOT bind to an editor or permanent-delete command in this change.

#### Scenario: Shift+F4 resolves to create
- **WHEN** `Shift+F4` is resolved against the default map
- **THEN** it yields `file.create`
