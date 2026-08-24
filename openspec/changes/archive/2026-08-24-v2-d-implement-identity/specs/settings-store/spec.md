## ADDED Requirements

### Requirement: The v1 UI settings carry an optional row-density choice

The versioned settings store SHALL carry an optional `ui.density` value of
`"compact"`, `"default"`, or `"comfortable"` that defaults to `"default"` when
absent. It SHALL be added additively within schema version 1 with no
migration: settings files written before this key load with it defaulted, and
readers unaware of the key SHALL ignore it without error. A value outside the
set SHALL be refused with a typed error and nothing SHALL be written. Saved
settings SHALL serialize the choice alongside the other `ui` fields, and the
setting SHALL be drivable headless like every other settings field.

#### Scenario: Legacy file loads with density defaulted

- **WHEN** a v1 settings file without `ui.density` is loaded
- **THEN** the store reports `density = "default"` and does not fail

#### Scenario: Out-of-set value refused

- **WHEN** an update names `ui.density = "cozy"`
- **THEN** the update is refused with a typed error and the stored file is
  unchanged

#### Scenario: The choice round-trips through save

- **WHEN** `ui.density` is set to `"compact"` and settings are saved and
  reloaded
- **THEN** the reloaded store reports `density = "compact"`
