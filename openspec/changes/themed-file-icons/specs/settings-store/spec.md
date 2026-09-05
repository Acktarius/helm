## ADDED Requirements

### Requirement: The v1 UI settings carry an optional icon-size choice

The versioned settings store SHALL carry an optional `ui.icon_size` value from a
documented bounded set, defaulting to a shipped value when absent. It SHALL be
added additively within schema version 1 with no migration: settings files
written before this key load with it defaulted, and readers unaware of the key
SHALL ignore it without error. A value outside the set SHALL be refused with a
typed error and nothing SHALL be written. The choice SHALL be independent of
`ui.density` — neither value SHALL constrain or override the other. Saved
settings SHALL serialize the choice alongside the other `ui` fields, and the
setting SHALL be drivable headless like every other settings field.

#### Scenario: Legacy file loads with icon size defaulted

- **WHEN** a v1 settings file without `ui.icon_size` is loaded
- **THEN** the store reports the shipped default and does not fail

#### Scenario: Out-of-set value refused

- **WHEN** an update names an `ui.icon_size` value outside the documented set
- **THEN** the update is refused with a typed error and the stored file is
  unchanged

#### Scenario: The choice round-trips through save

- **WHEN** `ui.icon_size` is set to a valid non-default value and settings are
  saved and reloaded
- **THEN** the reloaded store reports that value

#### Scenario: Icon size and density are independent

- **WHEN** `ui.density` and `ui.icon_size` are set to any combination of their
  valid values
- **THEN** both are stored and reported exactly as set, with neither adjusted to
  accommodate the other
