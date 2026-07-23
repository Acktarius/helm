# frontend-api Specification

## Purpose
TBD - created by archiving change phase-0-bedrock. Update Purpose after archive.
## Requirements
### Requirement: Bounded list window query
The frontend API SHALL expose `Query::ListWindow { path, offset, len }` returning `WindowResult { rows, total }` where `rows.len()` MUST NOT exceed the requested `len`.

#### Scenario: Window respects len
- **WHEN** a consumer requests `ListWindow` with `len = N`
- **THEN** the returned `WindowResult.rows` contains at most `N` entries

### Requirement: Command Query Event contract seeded
The API SHALL define serde-serializable `Command`, `Query`, and `Event` enums, each with at least one real variant (`Command::Navigate`, `Query::ListWindow`, `Event::ListingInvalidated`).

#### Scenario: Types serialize
- **WHEN** seeded Command, Query, and Event values are serialized
- **THEN** serialization succeeds without error

### Requirement: Schema snapshot guard
The public API surface MUST be guarded by a committed JSON Schema snapshot test. Any shape change SHALL fail CI until the snapshot is explicitly updated in the same change.

#### Scenario: Schema drift fails tests
- **WHEN** a public API field is renamed without updating the snapshot
- **THEN** the schema snapshot test fails

