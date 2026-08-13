## MODIFIED Requirements

### Requirement: A terminal keymap variant ships as data
`helm-core` SHALL ship a terminal keymap variant that layers over the default Total Commander map, adding or overriding chords that terminals commonly cannot deliver and terminal-specific UI entry points, without redefining the whole base map. The terminal variant SHALL bind `F2` to `queue.panel_open`. F3–F8, Tab, Enter, and Backspace MUST remain bound to their default commands on the layered map, and the base default map MUST remain unchanged by the F2 addition.

#### Scenario: Layered map keeps F8 on trash
- **WHEN** the default map is layered with the terminal variant and `F8` is resolved
- **THEN** the result is `file.trash` (or the recoverable-delete command id if renamed)

#### Scenario: Variant adds an alternate without removing the base chord
- **WHEN** the terminal variant adds an alternate chord for a command already bound in the base
- **THEN** both the base chord and the alternate resolve to that command

#### Scenario: F2 opens the TUI job panel entry point
- **WHEN** F2 is resolved against the default map layered with the terminal variant
- **THEN** the result is `queue.panel_open` with no arguments

#### Scenario: Base map is unchanged by the terminal entry point
- **WHEN** F2 is resolved against the base default map without the terminal variant
- **THEN** it does not resolve to `queue.panel_open`

#### Scenario: User override can replace the terminal binding
- **WHEN** a user keymap layer rebinds or masks F2 after the terminal variant
- **THEN** the composed map follows the user layer and the TUI does not intercept F2 locally

