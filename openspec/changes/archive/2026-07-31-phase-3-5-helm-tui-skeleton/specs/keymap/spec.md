## ADDED Requirements

### Requirement: A terminal keymap variant ships as data
`helm-core` SHALL ship a terminal keymap variant that layers over the default Total Commander map, adding or overriding chords that terminals commonly cannot deliver, without redefining the whole base map. F3–F8, Tab, Enter, and Backspace MUST remain bound to their default commands on the layered map.

#### Scenario: Layered map keeps F8 on trash
- **WHEN** the default map is layered with the terminal variant and `F8` is resolved
- **THEN** the result is `file.trash` (or the recoverable-delete command id if renamed)

#### Scenario: Variant adds an alternate without removing the base chord
- **WHEN** the terminal variant adds an alternate chord for a command already bound in the base
- **THEN** both the base chord and the alternate resolve to that command
