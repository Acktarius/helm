## ADDED Requirements

### Requirement: History retention is two typed settings
The settings store SHALL carry an optional `[history]` section with `keep_days` (whole days, 0 to 3650, default 90, where 0 means no age limit) and `keep_jobs` (10 to 100,000, default 1,000). A missing section or field SHALL read as its default. An out-of-range value SHALL be refused with a message naming the allowed range and the setting left unchanged. Saving a lower value SHALL apply the new retention to History at once; a dry run SHALL report how many finished jobs would be removed without saving. Both settings SHALL be readable and writable headless from `helm-cli` with `--json` output, and documented in the agent settings guide.

#### Scenario: Defaults when absent
- **WHEN** a settings file has no `[history]` section
- **THEN** History keeps up to 1,000 finished jobs for 90 days

#### Scenario: Out of range is refused with the range
- **WHEN** `history.keep_jobs` is set to 5
- **THEN** the change is refused, the message names 10 to 100,000, and the stored value is unchanged

#### Scenario: Dry run before lowering
- **WHEN** `history.keep_days` is set to 7 as a dry run while 30 finished jobs are older than 7 days
- **THEN** the reply says 30 entries would be removed and nothing is saved or removed
