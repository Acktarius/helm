## MODIFIED Requirements

### Requirement: Pane chrome crosses the wire as bounded typed data
The API SHALL expose `Query::PaneChrome { tab }` and matching `QueryResult::PaneChrome(PaneChromeSnapshot)` with typed breadcrumbs, API provider identity, sort/direction, optional committed filter, and optional atomic capacity for the mounted location serving the pane path, but no listing total or rows. When capacity is present it SHALL contain both raw total bytes and raw available bytes; partial capacity SHALL NOT be representable. Core SHALL obtain the pair from the same longest cached typed-Location match used to refine provider identity and SHALL NOT refresh locations or probe storage while answering PaneChrome. Unknown tabs and absent workspaces SHALL return typed errors. Exhaustive consumers in helm-cli, helm-tui, the desktop bridge, and generated TypeScript SHALL be updated.

#### Scenario: Valid pane chrome includes mounted capacity
- **WHEN** a transport queries a valid tab nested beneath two matching cached typed locations with known capacity
- **THEN** serialization and dispatch return the longest matching location's complete raw capacity pair in the bounded snapshot without frontend fields, a listing total, rows, or a location refresh

#### Scenario: Capacity is unavailable
- **WHEN** the longest matching location has unknown capacity or no typed location matches the pane path
- **THEN** PaneChrome omits the capacity object while preserving the pane's usable provider, path, sort, and filter state

#### Scenario: Unknown tab fails closed
- **WHEN** pane chrome names an unknown opaque tab
- **THEN** the API returns the typed unknown-tab error and no other tab's state
