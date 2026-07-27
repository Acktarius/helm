## MODIFIED Requirements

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
