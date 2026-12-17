## MODIFIED Requirements

### Requirement: Find chooses the system index or the walk for each root
`find.start` SHALL accept an optional `index` criterion: `off`, `auto` or `require`. When omitted, it SHALL resolve to the `find.use_system_index` setting (`off` or `auto`) at submission, and the resolved value SHALL be recorded in the submitted query. With `off`, Find SHALL behave exactly as before this change. With `auto`, a root SHALL be answered from the system index only when all of these hold: the root is on the Local provider; the criteria are index-eligible; the probe reports `Available`; and coverage for the root is `Covered`. Every other root SHALL be walked, and the status SHALL record a typed fallback reason for it (`setting_off`, `no_backend`, `backend_unavailable`, `root_not_local`, `root_not_covered`, `coverage_unknown`, `criteria_not_supported`, `probe_timeout`). When an index query fails before producing any candidate, that root SHALL be walked with the failure as its reason. Auto SHALL walk depth-zero roots directly without a probe. Auto SHALL also walk a root after a provider failure or candidate limit even after candidates have arrived, preserving already published identities without duplicating hits. With `require`, any root that would not be index-answered SHALL fail `find.start` with a typed `IndexUnavailable { root, reason }` error before the prior session, its hits or the search history are changed. Overlapping roots SHALL still yield each entry at most once across both sources.

#### Scenario: Auto with no index equals the walk
- **WHEN** `find.start` runs with `index: auto` and the fake index is unavailable
- **THEN** the hit set equals that of `index: off` and the status records `backend_unavailable` for each root

#### Scenario: Mixed roots
- **WHEN** an `auto` search has a covered local root and a mounted SFTP root
- **THEN** the local root is index-answered, the SFTP root is walked with reason `root_not_local`, and both roots' hits are in one session

#### Scenario: Require fails before touching the prior session
- **WHEN** a session holds hits and `find.start` runs with `index: require` over a root the index does not cover
- **THEN** it returns `IndexUnavailable` naming the root and `root_not_covered`, and the prior session and hits are unchanged

#### Scenario: Content criteria walk
- **WHEN** an `auto` search includes a content pattern
- **THEN** every root is walked with reason `criteria_not_supported` and no index query is issued

#### Scenario: Auto can recover from a partial index
- **WHEN** Auto reaches the candidate limit or a provider error
- **THEN** it searches that root directly without duplicating the verified hits

### Requirement: Index-answered results state their source and limits
The find status and submitted-query metadata SHALL report a source for each root: `walk`, or `index` with the backend, freshness, omissions, stale-entry count and whether the candidate limit was reached. An index-answered root SHALL NOT be reported as exhaustive folder coverage. A search with any index-answered root SHALL report its completed outcome as complete from index, distinct from a complete folder search. In index-only mode reaching the candidate limit SHALL be reported as partial coverage with reason `index_limit_reached`.

#### Scenario: Locate freshness is reported
- **WHEN** a search is answered from a fake locate-style index with freshness `AsOf` 30 hours ago
- **THEN** `FindStatus` reports source `index`, that timestamp and the backend's omissions, and the outcome is complete from index

#### Scenario: Limit is partial coverage
- **WHEN** an index-only root reaches the candidate limit
- **THEN** the status reports partial coverage with `index_limit_reached` and the hits verified so far remain queryable
