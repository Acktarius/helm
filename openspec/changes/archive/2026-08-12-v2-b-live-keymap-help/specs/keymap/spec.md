## ADDED Requirements

### Requirement: F1 opens live-keymap Help through core resolution
The shipped default keymap SHALL bind `F1` to `ui.help_open`, and the binding SHALL be snapshot-guarded with the rest of the default map. Help MUST open only when the active keymap resolves the entered chord to that command; the desktop MUST NOT intercept F1 independently of core resolution.

#### Scenario: Default F1 resolves to Help
- **WHEN** the default keymap resolves the F1 chord
- **THEN** it returns `ui.help_open`

#### Scenario: Rebinding changes F1 behavior
- **WHEN** the active keymap moves `ui.help_open` away from F1 or binds F1 to another command
- **THEN** the desktop follows the new core resolution and does not hardcode Help on F1
