## ADDED Requirements

### Requirement: The v1 settings carry an optional favorite health recording switch
The versioned settings store SHALL carry an optional `favorites.record_health` boolean that defaults to `true` when absent. It SHALL be added additively within schema version 1 with no migration. Load/save, typed settings query/update, and `helm-cli settings` SHALL round-trip it. Setting it to `false` SHALL clear the recorded health from the favorite state sidecar, keep recorded identities, and stop health recording until it is set to `true` again. Recording then starts from empty health.

#### Scenario: Legacy file defaults to recording
- **WHEN** a v1 settings file without `favorites.record_health` is loaded
- **THEN** the store reports `record_health = true` and does not fail

#### Scenario: Disabling clears health but keeps identity
- **WHEN** the CLI sets `favorites.record_health` to `false`
- **THEN** a fresh sidecar load has no health for any favorite, recorded identities remain, and later opens record no health

#### Scenario: The switch round-trips through save
- **WHEN** `favorites.record_health` is saved as `false` and settings are reloaded
- **THEN** the typed settings query reports `false`
