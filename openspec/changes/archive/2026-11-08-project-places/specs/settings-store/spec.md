## ADDED Requirements

### Requirement: Project places setting persists
The typed settings store SHALL carry an optional boolean `navigation.project_places` in the `navigation` section, defaulting to `true` when absent. It SHALL be added additively with no migration: files written before the key load with it defaulted, and readers unaware of the key SHALL ignore it without error. Load/save, typed settings query/update and `helm-cli settings` SHALL round-trip the field, and the checked settings example SHALL document it. A rejected write MUST leave the prior stored value unchanged.

#### Scenario: Legacy file loads with project places enabled
- **WHEN** a settings file without `navigation.project_places` is loaded
- **THEN** the store reports `project_places = true` and does not fail

#### Scenario: Disabled value round-trips
- **WHEN** `navigation.project_places` is set to `false` through `helm-cli settings`, saved and reloaded
- **THEN** the reloaded store reports `project_places = false`
