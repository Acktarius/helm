## ADDED Requirements

### Requirement: Cached discovery candidates are readable over the wire API
The API SHALL expose workspace-scoped `Query::DiscoveredLocations` and a matching
result containing at most 128 candidates plus bounded typed browse errors. Each
candidate SHALL carry instance name, service type, host, port, SMB/SFTP kind, optional
correlated Location id, and a core-owned next-step hint. The query MUST read only the
latest workspace cache, MUST NOT perform discovery, MUST contain no credentials, and
MUST fail with typed `NoWorkspace` when no workspace is open. The complete additive
shape SHALL be schema-snapshot guarded and transport-neutral.

#### Scenario: Cached candidates survive serialization
- **WHEN** a workspace cache contains one SFTP candidate and one correlated SMB candidate
- **THEN** the query round-trip preserves their typed kinds, host/port values, optional Location id, and no secret material

#### Scenario: Partial errors cross beside successes
- **WHEN** a discovery run records a successful candidate and a per-service browse error
- **THEN** the query returns both in one bounded result rather than converting the partial error into a failed query

#### Scenario: No workspace rejects discovery query
- **WHEN** a consumer queries discovered locations without a workspace
- **THEN** the API returns typed `NoWorkspace`

#### Scenario: Schema guards discovery shapes
- **WHEN** API schema snapshot tests run
- **THEN** the discovery query, result, candidate kind, candidate fields, and typed error fields match the committed snapshot
