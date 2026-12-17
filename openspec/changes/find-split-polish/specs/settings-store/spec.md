## MODIFIED Requirements

### Requirement: Find carries a system-index setting
The v1 settings store SHALL carry an optional `find.use_system_index` field in the `[find]` section. It accepts `off` or `auto` and defaults to `auto` when absent. It SHALL be added additively within version 1 without migration, and readers unaware of it SHALL ignore it. Load/save, typed settings query/update, the checked settings example and `helm-cli settings` SHALL round-trip it. `helm-cli settings` SHALL support `--json` and `--dry-run` for it. Any other value, including `require`, SHALL be refused with a typed error naming the key, and nothing SHALL be written. Desktop and TUI Settings SHALL label it "Fast name search with the system index". Its one-sentence explanation SHALL say that name searches on this computer's drives use the system index when it covers them, and that results may miss files changed since the index last updated. Settings SHALL show the current backend availability beside it, offer Reset to default (Auto), and be findable by "Everything", "Spotlight", "locate" and "index".

#### Scenario: Legacy file defaults to off
- **WHEN** a v1 settings file explicitly specifies `off`
- **THEN** Find searches folders unless overridden

#### Scenario: Missing choice uses Auto
- **WHEN** a v1 settings file without `find.use_system_index` is loaded
- **THEN** the store reports `auto` and Find checks eligible roots unless a search asks otherwise

#### Scenario: Dry run then write
- **WHEN** `helm-cli settings set find.use_system_index off --dry-run --json` runs and is then repeated without `--dry-run`
- **THEN** the dry run reports the change without writing, and the real run persists `off`, which a fresh load reports

#### Scenario: Require is not a stored default
- **WHEN** an update sets `find.use_system_index` to `require`
- **THEN** it fails with a typed error naming the key and the stored file is unchanged
