## MODIFIED Requirements

### Requirement: Find results are readable over the wire API
The API SHALL expose the active find session through a windowed query returning the existing listing window contract (rows whose name carries the full path of each hit) plus progress metadata: completeness, enumeration phase, total hits so far, and the find cursor. Window requests SHALL remain bounded by offset and length. The observation SHALL additionally distinguish a stopped partial search from successful exhaustion and failure, and include the bounded submitted-query metadata needed to label and reopen results independently of an unsent frontend draft. Existing completeness/enumeration semantics SHALL remain compatible; missing legacy outcome metadata SHALL be treated as unknown rather than proof of successful exhaustion. A bounded count/metadata-only query SHALL support background status without fetching hidden result rows.

#### Scenario: Bounded find window with progress
- **WHEN** `find.start` is running and the frontend queries a find window
- **THEN** the result contains at most the requested number of rows and reports the enumeration phase and hit count at that moment

#### Scenario: Completed find reports completeness
- **WHEN** the walk has finished and a find window is queried
- **THEN** the result marks the session complete so a poller can stop

#### Scenario: Stop remains distinguishable after requery
- **WHEN** a running search is stopped and a new frontend controller queries it
- **THEN** the observation identifies stopped partial results and the submitted criteria rather than claiming successful exhaustion

#### Scenario: Background status does not fetch rows
- **WHEN** a hidden desktop dialog needs current status for its background-search control
- **THEN** its bounded observation fetches counts/status only and does not allocate a full result window

## ADDED Requirements

### Requirement: Close find results is exposed through the shared command catalog
The existing Exec/registry path SHALL expose `find.close_results` with a typed optional `tab` argument (opaque tab ID), a user-facing title, description and availability. API/catalog snapshots and generated consumers SHALL be updated deliberately. CLI and TUI SHALL be able to invoke the same command; desktop-only dismissal changes SHALL NOT change TUI Escape semantics.

#### Scenario: CLI proves pane-local close
- **WHEN** a CLI workspace starts a search, feeds a tab, invokes `find.close_results` and queries the listing and search
- **THEN** the tab is a real-directory listing again, its state is preserved, and find results remain queryable

#### Scenario: Terminal command catalog exposes close
- **WHEN** a fed terminal tab opens Commands
- **THEN** Close find results is available through the shared catalog and dispatches the same operation without needing a new global key binding

### Requirement: Expanded criteria and result views are shared bounded contracts
The API SHALL expose typed expanded criteria, preset/history operations, stable hit/session identity, result refinement/sort, filtered/collected counts and paged skip reasons. Root arrays SHALL be bounded to 16, saved searches to 100 and recent criteria to 10; result and preview payloads SHALL retain explicit bounds. CLI, desktop and TUI consumers and schemas/catalog snapshots SHALL be updated together. Legacy argument/index behavior and persisted schema versions SHALL have documented compatibility semantics. No opaque environment variable SHALL contain saved criteria.

#### Scenario: CLI and desktop use the same search contract
- **WHEN** equivalent multi-root excluded-content criteria and result refinement are submitted through CLI and desktop
- **THEN** both consume the same core behavior and bounded hit identities, and neither implements separate filesystem filtering

#### Scenario: Stale reordered hit action is rejected
- **WHEN** an action references an expired search identity after replacement
- **THEN** it returns an explicit stale-session error rather than acting on the same row number in the new search
