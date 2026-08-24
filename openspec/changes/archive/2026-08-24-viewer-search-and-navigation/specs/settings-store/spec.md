## ADDED Requirements

### Requirement: F3 and quick-view Wrap choices persist independently

The v1 typed settings store SHALL carry optional boolean fields
`viewer.wrap_f3` and `viewer.wrap_quick_view`, both defaulting to false when
absent. Load/save, typed settings query/update, and `helm-cli settings` SHALL
round-trip each field independently. A rejected write MUST leave the prior
stored values unchanged.

#### Scenario: Older settings keep unwrapped defaults
- **WHEN** a valid v1 settings file omits both Wrap fields
- **THEN** it loads with F3 wrapping false and quick-view wrapping false

#### Scenario: Wrap choices round-trip independently
- **WHEN** F3 wrapping is saved true and quick-view wrapping false
- **THEN** a fresh load and typed settings query report those exact distinct values

#### Scenario: Headless update changes one Wrap setting only
- **WHEN** the CLI updates `viewer.wrap_quick_view` without naming `viewer.wrap_f3`
- **THEN** only the quick-view value changes and the F3 value remains stored

