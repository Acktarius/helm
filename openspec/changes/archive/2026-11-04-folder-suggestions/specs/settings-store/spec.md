## ADDED Requirements

### Requirement: Navigation settings carry folder-suggestion controls
The v1 settings store SHALL carry four optional fields in the `[navigation]` section that holds `navigation.record_recent_folders`:

- `navigation.folder_suggestions` (boolean), defaulting to the compiled gate-bound default;
- `navigation.suggest_network_folders` (boolean), defaulting to false;
- `navigation.suggest_removable_folders` (boolean), defaulting to false;
- `navigation.suggestion_exclusions` (array of strings), defaulting to empty, with at most 64 patterns of at most 512 UTF-8 bytes each.

The fields SHALL be added additively within version 1 without migration. Older files SHALL load with the defaults, and readers unaware of the fields SHALL ignore them. Typed settings query and update, the checked example file and `helm-cli settings` SHALL round-trip each field independently. The CLI SHALL accept the exclusion list as a JSON array of strings. A wrong type, an invalid pattern or an over-bound list SHALL be refused with a typed error naming the key or the entry, and nothing SHALL be written. A saved change that alters the effective suggestion state SHALL trigger the folder-suggestions side effects: deletion when effectively disabled, and purging when exclusions are added.

#### Scenario: Legacy file loads with suggestion defaults
- **WHEN** a v1 settings file without the new fields is loaded
- **THEN** the exclusion list is empty, both include settings are false, and `folder_suggestions` equals the compiled default

#### Scenario: Fields round trip independently
- **WHEN** `navigation.suggest_network_folders` is set true and a two-pattern exclusion list is saved without naming any other field
- **THEN** a fresh load reports exactly those values, and every other setting keeps its stored value

#### Scenario: Bad list is refused without writing
- **WHEN** an update supplies `navigation.suggestion_exclusions` as a string, or as a list containing a 600-byte pattern
- **THEN** it fails with a typed error naming the key or the entry, and the stored file is unchanged

#### Scenario: Explicit false survives a default change
- **WHEN** a user has stored `navigation.folder_suggestions = false` and a build with a default of true loads the file
- **THEN** the setting reads false and no suggestions file is created
