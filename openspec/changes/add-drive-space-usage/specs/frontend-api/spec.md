## MODIFIED Requirements

### Requirement: Locations are queryable

The API SHALL expose a workspace-scoped `Query::Locations` that returns the current Locations registry as a bounded list of wire `LocationInfo` values (id, label, kind, root path, optional total bytes, and optional available bytes). Capacity values MUST remain raw integers, MUST be present together or absent together, and MUST NOT be replaced with formatted text or percentages at the API boundary. The query MUST fail with a typed `NoWorkspace` error when no workspace is open. Results MUST NOT include full directory listings. Additions MUST be snapshot-guarded and transport-neutral.

#### Scenario: Live workspace returns locations

- **WHEN** a consumer queries Locations with a live workspace that has at least one system or local location with known capacity
- **THEN** the result includes that location's id, label, kind, root, total bytes, and available bytes

#### Scenario: Unknown capacity stays absent

- **WHEN** a Location has no capacity data
- **THEN** its wire value has neither total bytes nor available bytes

#### Scenario: No workspace rejects locations query

- **WHEN** a consumer queries Locations without a workspace
- **THEN** the API returns a typed `NoWorkspace` error

#### Scenario: Snapshot guard covers the addition

- **WHEN** the schema snapshot tests run after this change
- **THEN** `LocationInfo` contains optional `total_bytes` and `available_bytes`
