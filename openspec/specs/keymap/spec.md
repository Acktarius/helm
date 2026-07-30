# keymap Specification

## Purpose
TBD - created by archiving change phase-2a-core-ui-state. Update Purpose after archive.
## Requirements
### Requirement: Keymaps are data mapping chords to command ids
Keymaps SHALL be loaded from TOML data binding a chord to a command id with optional arguments. Keymap data MUST NOT contain behavior — only bindings — so that rebinding never requires a code change. Malformed keymap data MUST fail loading with a typed, actionable error rather than being silently ignored.

#### Scenario: Binding resolves to its command
- **WHEN** a keymap binds a chord to a registered command id and that chord is resolved
- **THEN** the resolution yields that command id

#### Scenario: Binding to an unknown command fails loudly
- **WHEN** a keymap binds a chord to a command id that is not registered
- **THEN** loading fails with an error naming the offending binding

#### Scenario: Malformed keymap is rejected
- **WHEN** a keymap file contains an unparseable chord
- **THEN** loading fails with an error identifying the chord and its location

### Requirement: Chord resolution happens in core
Key chord resolution SHALL be performed by `helm-core`, including modifier and named-key parsing and multi-key prefix chords. Frontends forward key events and MUST NOT map keys to behavior themselves.

Until now this was verified only against `helm-cli`, which resolves one chord per invocation and never feels latency. A graphical shell resolves a chord per keystroke, in a render loop, and is therefore the first frontend with a real incentive to cheat — handling arrow keys locally "just for responsiveness" is exactly how a second frontend becomes a rewrite instead of a data file. **If per-keystroke resolution proves too slow, the remedy is a core-side query returning the binding table, never a keymap in the frontend.**

#### Scenario: Modified chord resolves
- **WHEN** the chord `Ctrl+PgUp` is resolved against the default map
- **THEN** the parent-directory command id is returned

#### Scenario: Prefix chord awaits its second key
- **WHEN** the first key of a two-key prefix chord is resolved
- **THEN** the resolver reports a pending prefix state rather than a command

#### Scenario: Completed prefix chord resolves
- **WHEN** the second key of a pending prefix chord arrives
- **THEN** the bound command id is returned and the pending state clears

#### Scenario: Unbound chord resolves to nothing
- **WHEN** a chord with no binding is resolved
- **THEN** no command is returned and no error is raised

#### Scenario: A graphical frontend maps no keys itself
- **WHEN** the desktop shell's rendering layer is inspected
- **THEN** it forwards chords to core for resolution and contains no mapping from keys to commands

### Requirement: Variant layers overlay a base map
The keymap system SHALL support layering a variant map over a base map, where the variant adds or overrides bindings without redefining the base. This exists so the terminal-safe alternates `helm-tui` needs at Phase 3½ are a data file rather than a code change.

#### Scenario: Variant adds an alternate chord
- **WHEN** a variant layer binds an additional chord to a command already bound in the base map
- **THEN** both chords resolve to that command

#### Scenario: Variant overrides a base binding
- **WHEN** a variant layer binds a chord that the base map binds to a different command
- **THEN** the variant's binding wins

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

### Requirement: Default bindings are snapshot-guarded
The default keymap SHALL be covered by a committed snapshot of command ids and their default bindings. Changing or removing a default binding MUST fail CI until the snapshot is deliberately updated in the same change, making the Total Commander compatibility contract mechanically enforced rather than prose.

#### Scenario: Silent binding change fails CI
- **WHEN** a default binding is changed without updating the committed snapshot
- **THEN** the snapshot test fails

#### Scenario: Deliberate change passes with an updated snapshot
- **WHEN** a default binding is changed and the snapshot is updated in the same change
- **THEN** the snapshot test passes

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

