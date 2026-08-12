## ADDED Requirements

### Requirement: Pane chrome crosses the wire as bounded typed data
The API SHALL expose `Query::PaneChrome { tab }` and matching `QueryResult::PaneChrome(PaneChromeSnapshot)` with typed breadcrumbs, API provider identity, sort/direction, and optional committed filter, but no total or rows. Unknown tabs and absent workspaces SHALL return typed errors. Exhaustive consumers in helm-cli, helm-tui, the desktop bridge, and generated TypeScript SHALL be updated.

#### Scenario: Valid pane chrome round-trip
- **WHEN** a transport queries a valid tab's pane chrome
- **THEN** serialization and dispatch return the bounded snapshot without frontend fields or a listing total

#### Scenario: Unknown tab fails closed
- **WHEN** pane chrome names an unknown opaque tab
- **THEN** the API returns the typed unknown-tab error and no other tab's state

### Requirement: Provider identity has a stable wire mirror
`helm_api::ProviderKind` SHALL be the deliberately exhaustive, schema-versioned transport enum `Unknown`, `System`, `Local`, `Network`, `Sftp`, `Archive`, and `Virtual`, with existing serde spellings snapshot-guarded. Core SHALL explicitly convert every `helm_vfs::ProviderKind` and own stable fallback labels; System/Network SHALL arise only by longest typed Location refinement after VFS Local. API Unknown means an existing unclassified provider, not acceptance of arbitrary future JSON variants.

#### Scenario: Every provider conversion and spelling is stable
- **WHEN** tests cover all VFS/API variants, Local refinements, and fallback labels
- **THEN** Fake maps to Virtual, unknown maps to Unknown, and schema snapshots preserve every wire spelling

### Requirement: Availability and connection identity are wire-visible
`LocationInfo` and `ConnectionInfo` SHALL carry typed availability, and `ConnectionInfo` SHALL retain `connected` and carry computed `location_id`, without probe metadata.

#### Scenario: Shared identity and separate axes survive serialization
- **WHEN** matching Location and connection records cross the API
- **THEN** equal `location_id`, typed availability, and deterministic `connected` state survive the snapshot-guarded round-trip
