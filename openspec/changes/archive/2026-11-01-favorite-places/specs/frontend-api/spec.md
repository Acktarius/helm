## ADDED Requirements

### Requirement: Place records cross the API as bounded typed data
Favorite observations and folder-search results SHALL carry each record's kind. A single-folder record SHALL carry its one typed target. A pair SHALL carry its left and right typed targets. Each target SHALL carry its optional view preset as typed fields: sort key and direction, filter, hidden-entry visibility and cursor landing.

Group observations SHALL expose the number of entries eligible to open as tabs. Mutation arguments that create or edit pairs or presets SHALL carry the expected store revision. They SHALL be validated by the same bounds as the store.

Public values SHALL contain no credentials. Consumers SHALL NOT fabricate mount paths for remote sides.

#### Scenario: CLI and desktop read the same pair
- **WHEN** the CLI adds a pair with a preset on its right side and a fresh desktop queries favorites
- **THEN** both observe the same record ID, kind, sides, targets and preset through their wire contracts

#### Scenario: Oversized preset is refused at the boundary
- **WHEN** a mutation carries a preset filter above 256 UTF-8 bytes
- **THEN** the API returns the store's typed field error, and no mutation is applied

### Requirement: Place activation outcomes and Undo receipts are typed and bounded
Pair activation results SHALL report each side as opened, reused, pending connection, failed with a typed cause, or stale, together with the affected tab IDs. Group activation results SHALL report each of at most 16 attempted entries by record ID with the same outcome kinds or a typed skip reason. Entries not attempted SHALL be summarized by count.

Results SHALL state whether an Undo-open receipt is available. Undo-open results SHALL report each affected tab as closed, returned through history, left because it changed, or already gone.

The following SHALL be distinct typed errors:
- a pair side failing validation
- a missing side argument in pick-only resolution
- a group exceeding the tab limit, carrying the eligible count and the limit
- an empty group
- nothing to undo
- a stale capture

Connection acceptance SHALL remain distinct from listing success.

#### Scenario: Truncated group reports counts
- **WHEN** a group with 20 eligible entries is opened with truncation accepted
- **THEN** the result lists 16 per-entry outcomes and reports 4 entries not attempted, without enumerating the remaining records

#### Scenario: Pending remote side is not success
- **WHEN** a pair's remote side has been accepted but its listing has not completed
- **THEN** that side is reported as pending connection, not as opened

### Requirement: Place wire changes update every consumer deliberately
Adding record kinds, presets, activation outcomes and Undo open SHALL follow the repository's API compatibility and versioning narrative. Schema snapshots, generated desktop types, CLI grammar and output, and exhaustive TUI consumers SHALL be updated in the same change. A consumer built only for single-folder favorites SHALL NOT be left to misread a pair as a folder.

#### Scenario: Exhaustive consumers handle pairs
- **WHEN** the updated TUI and CLI read a collection containing a pair
- **THEN** each presents or prints the pair's two sides without panicking and without treating either side as the record's only target
