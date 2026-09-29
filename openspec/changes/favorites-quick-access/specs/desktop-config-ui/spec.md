## ADDED Requirements

### Requirement: The keymap editor shows and removes argument-bearing bindings
The Settings Keymap section SHALL list every chord of a command, including argument-bearing chords, with each argument-bearing chord's resolved target (favorite label, missing, needs repair or unavailable). A favorite chord SHALL offer Remove shortcut, which resets that chord, and Change, which re-captures a chord for the same favorite ID after the core binding preview. Capturing a new chord from the command-level control SHALL continue to create argument-free bindings only; new favorite shortcuts SHALL be created from the favorites manager or helm-cli. Keymap search SHALL match favorite labels of bound chords.

#### Scenario: Favorite chord is listed with its target
- **WHEN** the Keymap section is opened with `Alt+Shift+H` bound to favorite `Helm`
- **THEN** the Go to Favorite command shows `Ctrl+D` and `Alt+Shift+H → Helm`, each with its own controls

#### Scenario: Removing a missing favorite's chord
- **WHEN** a chord points to a missing favorite and the user chooses Remove shortcut
- **THEN** the chord is reset, the row no longer lists it and the chord resolves to its lower-layer binding or to nothing
