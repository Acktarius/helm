## ADDED Requirements

### Requirement: Folder suggestion observations are paged and typed
The API SHALL expose a paged folder-suggestions observation through core dispatch. The observation SHALL use a default window of 50 and a maximum of 200. Each record SHALL carry its stable result identity, typed local destination, display path, visit value, last-visit date and score for the current day. The observation SHALL also carry the total, a more flag, the store epoch, and a status that distinguishes effectively enabled, disabled by setting, inactive because a newer version wrote the store, inactive because a corrupt file could not be backed up, and recovered from corruption (with the backup path). Folder-query results SHALL expose the Suggested source and badge through the shared result metadata. The observation and the suggestion commands SHALL require a live workspace and SHALL return typed `NoWorkspace` otherwise. An oversized window SHALL return a typed invalid-limit error without allocating it.

#### Scenario: Status is explicit rather than an empty list
- **WHEN** the suggestions store is inactive because a newer version wrote it
- **THEN** the observation reports that status and reason, not an enabled empty list

#### Scenario: Workspace is required
- **WHEN** the suggestions observation or a suggestion command is dispatched without a workspace
- **THEN** dispatch returns typed `NoWorkspace`

#### Scenario: Window is bounded
- **WHEN** a caller requests 1,000 records
- **THEN** the API returns a typed invalid-limit error, and a request for 200 returns at most 200 records with total and more

### Requirement: Suggestion mutations report typed outcomes
Forget SHALL take a validated local folder path and an exclude flag. It SHALL report forgotten, not present, or forgotten with an exclusion added. Clear all SHALL report the removed count. A settings update that turns suggestions off SHALL report whether files were deleted, or name any file that remains. An update that adds exclusions SHALL report a completed or pending purge. Invalid path, invalid pattern, exclusion limit, lock busy, store inactive and I/O failure SHALL be distinct typed errors, and SHALL leave the live and durable state unchanged. Public values SHALL contain no data beyond the fields defined for the suggestions store.

#### Scenario: Forget of an unknown folder is not an error
- **WHEN** Forget names a valid local folder that has no record
- **THEN** the outcome is not present and no epoch change occurs

#### Scenario: Busy store is reported, not faked
- **WHEN** Clear all cannot acquire the store lock within its bounded wait
- **THEN** it returns a typed busy error, and live suggestions and the file keep their records

### Requirement: Suggestion wire changes update every consumer deliberately
The new observation, commands, settings fields, Suggested source value and media classification SHALL be introduced under the API compatibility narrative in effect at implementation time, with updated schema snapshots, generated desktop types, CLI output, and exhaustive TUI matches in the same change. Consumers that do not render suggestions SHALL treat the Suggested source as an ordinary non-favorite folder result, not as an error.

#### Scenario: Snapshot and generated types agree
- **WHEN** the API schema snapshot tests and desktop type generation run after the change
- **THEN** both include the suggestion query, commands, outcome and status types and the Suggested source value, with no unreviewed snapshot differences

#### Scenario: Unaware consumer stays safe
- **WHEN** a folder result carries the Suggested source to a consumer that has no Suggested styling
- **THEN** it renders and activates the result as a folder destination without panicking
