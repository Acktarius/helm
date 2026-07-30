## MODIFIED Requirements

### Requirement: Total Commander default map ships as the default
The shipped default keymap SHALL implement the Total Commander bindings for the navigation and selection commands, together with the documented deviations for quick filter and the command palette.

It SHALL additionally bind the file operations the engine backs, at the chords `ARCHITECTURE.md` §7.1 names: `F5` copy, `F6` move, `Shift+F6` rename in place, `F7` new directory, and `Shift+Delete` permanent delete.

The permanent-delete chord SHALL be spelled `Shift+Delete`. §7.1 writes it informally as `Shift+Del`, and the chord grammar names that key `Delete`; the short form is rejected as an unrecognised key name and the binding would fail to load rather than fail loudly.

#### Scenario: TC navigation bindings resolve
- **WHEN** `Tab`, `Enter`, `Backspace`, `Ctrl+PgUp`, `Ctrl+PgDn`, `Ctrl+R`, `Ctrl+U`, `Ctrl+T`, and `Ctrl+W` are resolved against the default map
- **THEN** each yields its corresponding Total Commander command

#### Scenario: TC selection bindings resolve
- **WHEN** `Insert`, `Space`, `Ctrl+A`, and the numeric pad select, deselect, and invert chords are resolved
- **THEN** each yields its corresponding selection command

#### Scenario: TC file operation bindings resolve
- **WHEN** `F5`, `F6`, `Shift+F6`, `F7`, and `Shift+Delete` are resolved against the default map
- **THEN** each yields its corresponding file operation command

#### Scenario: The default map loads without an unrecognised chord
- **WHEN** the shipped default keymap is loaded
- **THEN** every chord in it parses, and no binding is silently dropped

## ADDED Requirements

### Requirement: Delete-to-trash chords stay unbound while trash is unimplemented
`F8` and `Delete` SHALL remain unbound in the default keymap for as long as the platform layer implements no trash, and SHALL NOT be bound to permanent deletion in the interim. The omission SHALL be recorded as a deliberate contract, with the condition that ends it.

To every Total Commander user these two keys mean *delete to trash* — recoverable, reflexive, pressed without looking. Binding them to an unrecoverable delete would meet the letter of §7.1's compatibility table and invert its meaning, and it is the one decision in this phase that cannot be taken back after a user has made it.

An unbound chord is honest: it does nothing, and the frontend does not swallow it.

#### Scenario: The delete-to-trash chords resolve to nothing
- **WHEN** `F8` and `Delete` are resolved against the default map
- **THEN** both are unbound

#### Scenario: Neither is bound to permanent deletion
- **WHEN** the default map is enumerated
- **THEN** the permanent-delete command's only binding is `Shift+Delete`

#### Scenario: The deviation is recorded with its expiry
- **WHEN** the keymap's documented deviations are consulted
- **THEN** they state that `F8` and `Delete` are unbound pending trash support, rather than leaving the gap unexplained
