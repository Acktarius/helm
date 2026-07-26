# frontend-api Specification

## Purpose
TBD - created by archiving change phase-0-bedrock. Update Purpose after archive.
## Requirements
### Requirement: Bounded list window query
The frontend API SHALL expose `Query::ListWindow { path, offset, len }` returning `WindowResult { rows, total, generation }` where `rows.len()` MUST NOT exceed the requested `len`. `Row` SHALL carry `name`, `size`, `is_dir`, `mtime`, `is_symlink`, and `is_hidden`.

#### Scenario: Window respects len
- **WHEN** a consumer requests `ListWindow` with `len = N`
- **THEN** the returned `WindowResult.rows` contains at most `N` entries

#### Scenario: Generation returned
- **WHEN** a consumer requests `ListWindow`
- **THEN** the result carries the listing's current generation counter

### Requirement: Command Query Event contract seeded
The API SHALL define serde-serializable `Command`, `Query`, and `Event` enums including `Command::Navigate`, `Command::SetSort { key, direction }`, `Command::SetFilter { pattern }`, `Query::ListWindow`, and `Event::ListingUpdated { generation, total }`.

#### Scenario: Types serialize
- **WHEN** seeded Command, Query, and Event values are serialized
- **THEN** serialization succeeds without error

#### Scenario: Sort and filter reachable through API
- **WHEN** a consumer dispatches `SetSort` or `SetFilter` followed by `ListWindow`
- **THEN** the returned window reflects the requested ordering or filtering

### Requirement: Schema snapshot guard
The public API surface MUST be guarded by a committed JSON Schema snapshot test. Any shape change SHALL fail CI until the snapshot is explicitly updated in the same change.

#### Scenario: Schema drift fails tests
- **WHEN** a public API field is renamed without updating the snapshot
- **THEN** the schema snapshot test fails

### Requirement: v1 snapshot bump is explicit
The `helm-api` schema snapshot SHALL be updated in this same change to the v1 shapes (per the regression contract); the snapshot test MUST pass against the committed snapshot.

#### Scenario: Snapshot matches v1
- **WHEN** the schema snapshot test runs after this change
- **THEN** it passes, and any later unreviewed shape change fails it

