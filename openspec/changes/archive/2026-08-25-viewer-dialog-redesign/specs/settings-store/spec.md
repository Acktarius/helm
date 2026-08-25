## ADDED Requirements

### Requirement: The F3 viewer's maximized preference persists

The v1 typed settings store SHALL carry an optional boolean field
`viewer.maximized_f3`, defaulting to false when absent. Load/save, typed
settings query/update, and `helm-cli settings` SHALL round-trip the field
independently of every other setting, and a rejected write MUST leave the
prior stored value unchanged.

#### Scenario: Older settings default to not maximized

- **WHEN** a valid v1 settings file omits `viewer.maximized_f3`
- **THEN** it loads with the F3 maximized preference false

#### Scenario: Maximized preference round-trips independently

- **WHEN** `viewer.maximized_f3` is saved true without naming any other
  setting
- **THEN** a fresh load and typed settings query report it true and every
  other setting keeps its stored value
