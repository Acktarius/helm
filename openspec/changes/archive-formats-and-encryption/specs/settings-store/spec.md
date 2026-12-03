## ADDED Requirements

### Requirement: Archive password memory is a typed setting
The typed settings store SHALL carry an optional `archive.remember_passwords` value in a new `archive` section, with values `while_open` and `until_exit`, defaulting to `while_open` when absent. It SHALL be added additively within schema version 1 with no migration. Load/save, typed settings query/update, and `helm-cli settings` (with `--json` output and a dry run that shows the change before writing) SHALL round-trip it, and the checked settings example SHALL document it. An invalid value SHALL be refused with an actionable error naming the allowed values, leaving the stored value unchanged. Changing the value from `until_exit` to `while_open` SHALL immediately forget passwords of archives that have no mount and no job holding them. The setting stores a preference only; it MUST NOT cause any password to be written to disk.

#### Scenario: Legacy file defaults to while-open
- **WHEN** a v1 settings file without an `archive` section is loaded
- **THEN** the store reports `remember_passwords = while_open` and does not fail

#### Scenario: Value round-trips and invalid value is refused
- **WHEN** `helm-cli settings set archive.remember_passwords until_exit` is saved and reloaded, and then `archive.remember_passwords forever` is attempted
- **THEN** the reloaded value is `until_exit`, the second write is refused with a message listing `while_open` and `until_exit`, and the stored value stays `until_exit`

#### Scenario: Dry run writes nothing
- **WHEN** `helm-cli settings set archive.remember_passwords until_exit --dry-run --json` runs
- **THEN** the JSON shows the old and new values and the settings file is unchanged
