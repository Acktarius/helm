## ADDED Requirements

### Requirement: The function-key-bar visibility flag crosses the settings boundary
The settings snapshot and update command SHALL carry the `fn_bar_hidden`
boolean across the wire: `UiSettingsSnapshot` SHALL expose it and the
`UpdateSettings` field bag SHALL accept it, in Rust and generated TypeScript. The field SHALL be snapshot-guarded like the
other settings fields, and its addition SHALL be a transport-neutral, additive
extension that requires no new query or command shape. Because a boolean has no
invalid values, the update path SHALL accept it without a refusal case.

#### Scenario: Snapshot exposes the flag
- **WHEN** the frontend queries settings
- **THEN** `UiSettingsSnapshot` includes `fn_bar_hidden` with its current boolean value

#### Scenario: Update command carries the flag
- **WHEN** the frontend sends `UpdateSettings` with `fn_bar_hidden` set
- **THEN** the command applies the new value and the next settings query reflects it

#### Scenario: Snapshot guard covers the addition
- **WHEN** the API schema snapshot is regenerated
- **THEN** it includes the `fn_bar_hidden` field and the snapshot guard passes with the updated fixture
