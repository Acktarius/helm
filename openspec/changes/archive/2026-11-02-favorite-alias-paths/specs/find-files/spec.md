## ADDED Requirements

### Requirement: Find root text accepts alias paths
`find.start` SHALL classify root text whose first character is `@` through the shared explicit-path parser and resolve it with pick-only resolution. A local alias destination SHALL become the walk root. A remote alias destination SHALL become the walk root only when its saved connection is currently mounted. Otherwise `find.start` SHALL fail with a typed not-connected error and SHALL NOT start a connection attempt. Any alias error SHALL fail before the prior find session is touched. Root text that does not begin with `@` SHALL be parsed exactly as before this change, and an omitted root SHALL keep defaulting to the active pane's folder.

#### Scenario: Alias root walks the favorite's sub-folder
- **WHEN** `find.start` runs with root `@proj/src` and name `*.rs` for a local favorite
- **THEN** the walk starts at the resolved `src` folder, and its hits match a run given the resolved absolute root

#### Scenario: Failed alias keeps the prior session
- **WHEN** a find session holds results and `find.start` is dispatched with root `@nosuch`
- **THEN** it returns the typed unknown-alias error, and the prior session and its results are unchanged

#### Scenario: Local alias cannot search an unrelated remote mount
- **WHEN** a local alias's resolved folder is routed through a non-Local provider
- **THEN** `find.start` returns a typed target-needs-repair alias error before starting a walk, replacing the prior session, recording history, or admitting a connection attempt
- **AND** ordinary absolute root text keeps its existing mounted-route behavior

#### Scenario: Saved connection does not own a shadowed child
- **WHEN** a saved connection is mounted but another mount owns the alias's resolved child folder
- **THEN** `find.start` returns a typed target-needs-repair alias error and retains the prior session, hits, and history without starting a walk or connection attempt
