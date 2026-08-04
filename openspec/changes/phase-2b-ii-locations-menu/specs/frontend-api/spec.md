## ADDED Requirements

### Requirement: Locations are queryable

The API SHALL expose a workspace-scoped `Query::Locations` that returns the
current Locations registry as a bounded list of wire `LocationInfo` values
(id, label, kind, root path). The query MUST fail with a typed `NoWorkspace`
error when no workspace is open. Results MUST NOT include full directory
listings. Additions MUST be snapshot-guarded and transport-neutral.

#### Scenario: Live workspace returns locations

- **WHEN** a consumer queries Locations with a live workspace that has at
  least one system or local location
- **THEN** the result includes that location's id, label, kind, and root

#### Scenario: No workspace rejects locations query

- **WHEN** a consumer queries Locations without a workspace
- **THEN** the API returns a typed `NoWorkspace` error

#### Scenario: Snapshot guard covers the addition

- **WHEN** the schema snapshot tests run after this change
- **THEN** `Query::Locations` and `LocationInfo` appear in the guarded
  snapshot
