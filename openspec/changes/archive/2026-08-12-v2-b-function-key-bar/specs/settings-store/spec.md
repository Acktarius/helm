## ADDED Requirements

### Requirement: The v1 UI settings carry an optional function-key-bar visibility flag
The versioned settings store SHALL carry an optional `ui.fn_bar_hidden` boolean
that defaults to `false` when absent. It SHALL be added additively within schema
version 1 with no migration: settings files written before this key load with it
defaulted, and readers unaware of the key SHALL ignore it without error. Saved
settings SHALL serialize the flag alongside the other `ui` fields.

#### Scenario: Legacy file loads with the flag defaulted
- **WHEN** a v1 settings file without `ui.fn_bar_hidden` is loaded
- **THEN** the store reports `fn_bar_hidden = false` and does not fail

#### Scenario: Older reader ignores the new key
- **WHEN** a settings file containing `ui.fn_bar_hidden` is read by a build that predates the key
- **THEN** the unknown key is ignored and the rest of the settings load normally

#### Scenario: The flag round-trips through save
- **WHEN** `ui.fn_bar_hidden` is set to `true` and settings are saved and reloaded
- **THEN** the reloaded store reports `fn_bar_hidden = true`
