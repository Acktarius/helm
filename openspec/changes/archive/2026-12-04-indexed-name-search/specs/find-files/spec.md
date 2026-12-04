## ADDED Requirements

### Requirement: Find chooses the system index or the walk for each root
`find.start` SHALL accept an optional `index` criterion: `off`, `auto` or `require`. When omitted, it SHALL resolve to the `find.use_system_index` setting (`off` or `auto`) at submission, and the resolved value SHALL be recorded in the submitted query. With `off`, Find SHALL behave exactly as before this change. With `auto`, a root SHALL be answered from the system index only when all of these hold: the root is on the Local provider; the criteria are index-eligible; the probe reports `Available`; and coverage for the root is `Covered`. Every other root SHALL be walked, and the status SHALL record a typed fallback reason for it (`setting_off`, `no_backend`, `backend_unavailable`, `root_not_local`, `root_not_covered`, `coverage_unknown`, `criteria_not_supported`, `probe_timeout`). When an index query fails before producing any candidate, that root SHALL be walked with the failure as its reason. When it fails after producing candidates, the root SHALL NOT be re-walked; it SHALL be reported as partial coverage with the error. With `require`, any root that would not be index-answered SHALL fail `find.start` with a typed `IndexUnavailable { root, reason }` error before the prior session, its hits or the search history are changed. Overlapping roots SHALL still yield each entry at most once across both sources.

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

### Requirement: Index candidates are verified before they become hits
For an index-answered root, every candidate SHALL become a hit only if all of these hold: the candidate maps to a Local-provider path under the root; the unchanged Find name matcher accepts its basename; depth and folder exclusions pass on its relative path; and fresh `metadata_no_follow` for the candidate and each ancestor below the root shows that it exists, that no ancestor is a directory link, and that hidden handling, kind, size and date criteria pass. Hit rows SHALL be built from that fresh metadata. A candidate that no longer exists SHALL be counted as a stale index entry and SHALL NOT be a hit. Ancestor metadata SHALL be cached per search, with at most 4,096 directories. Verified hits SHALL be appended to the existing session hit table in bounded batches. Jump, feed-to-listbox, refinement, Stop, Cancel and multi-rename SHALL work on them unchanged.

#### Scenario: Index and walk agree on an unchanged tree
- **WHEN** a property test builds a `FakeNameIndex` from a `FakeVfs` tree and runs random eligible criteria with `index: require` and with `index: off`
- **THEN** both runs yield the same hit set

#### Scenario: Deleted file is not reported
- **WHEN** a file is removed from the tree after the fake index was built and an index search matches its name
- **THEN** it is not a hit and the stale-entry count is 1

#### Scenario: Directory link ancestor is excluded
- **WHEN** an index candidate's path passes through a directory symlink below the root
- **THEN** the candidate is not a hit, matching the walk

#### Scenario: Index hits feed the pane
- **WHEN** an index-answered search completes and `find.feed_to_listbox` runs
- **THEN** the fed tab lists the verified hits, and Copy of marked hits from two folders behaves as for walked hits

### Requirement: Index-answered results state their source and limits
The find status and submitted-query metadata SHALL report a source for each root: `walk`, or `index` with the backend, freshness, omissions, stale-entry count and whether the candidate limit was reached. An index-answered root SHALL NOT be reported as exhaustive folder coverage. A search with any index-answered root SHALL report its completed outcome as complete from index, distinct from a complete folder search. Reaching the candidate limit SHALL be reported as partial coverage with reason `index_limit_reached`.

#### Scenario: Locate freshness is reported
- **WHEN** a search is answered from a fake locate-style index with freshness `AsOf` 30 hours ago
- **THEN** `FindStatus` reports source `index`, that timestamp and the backend's omissions, and the outcome is complete from index

#### Scenario: Limit is partial coverage
- **WHEN** an index-answered root reaches the candidate limit
- **THEN** the status reports partial coverage with `index_limit_reached` and the hits verified so far remain queryable

## MODIFIED Requirements

### Requirement: Find reports scanned-entry progress
The find session SHALL count every entry visited by the walk, plus every index candidate verified for an index-answered root, and expose the count so frontends can render honest progress. The session SHALL also expose the directory currently being listed while the walk runs, or the root whose index query is being verified (none once settled). The `Query::Find` result SHALL carry `scanned` and `current_dir` alongside the window and find cursor.

#### Scenario: Scanned count reflects the walk
- **WHEN** a find over a fixture tree completes
- **THEN** the query result's `scanned` equals the number of entries the walk visited

#### Scenario: Current directory while walking
- **WHEN** a find is mid-walk
- **THEN** the query result's `current_dir` names the directory being listed, and it is absent once the walk settles

#### Scenario: Scanned count reflects verified index candidates
- **WHEN** an index-answered search over a root receives 40 candidates and verifies all of them
- **THEN** the query result's `scanned` is 40 and no directory listing was performed for that root

### Requirement: helm-cli drives find end-to-end
`helm-cli` SHALL expose a find product path (dedicated `find` subcommand and/or workspace `exec find.start`) that runs against a real or FakeVfs-backed workspace and prints or queries domain results. The `find` subcommand SHALL expose flags for every engine filter (`--match-case`, `--regex`, `--whole-words`, `--target`, `--min-size`, `--max-size`, `--modified-within-days`, `--max-depth`, `--index off|auto|require`), omitting them from the wire args when unused, and SHALL print the scanned count and each root's source in its summary. `helm-cli find index-status --json` SHALL print the name-index probe and per-root coverage. Under the dev-fixtures feature, `--name-index-fixture <json>` SHALL inject a `FakeNameIndex`. A fixture-backed e2e MUST prove name and content search plus at least one of cancel, jump, or feed-to-listbox, and MUST drive at least regex, size, depth, and match-case filters through the real binary. A fixture-backed e2e MUST also prove an index-answered search, an `auto` fallback with its reason, a `require` failure, and the dropping of a stale index entry through the real binary.

#### Scenario: CLI name find
- **WHEN** `helm-cli find` (or workspace exec) runs with a name pattern against a fixture tree
- **THEN** the expected hit path appears in the domain output / window query

#### Scenario: CLI content find
- **WHEN** find runs with a content pattern against a fixture file containing that text
- **THEN** that file is reported as a hit

#### Scenario: CLI regex find
- **WHEN** `helm-cli find --regex --name 'report-\d+\.log'` runs against a fixture tree
- **THEN** only regex-matching paths are reported as hits

#### Scenario: CLI index find with a stale entry
- **WHEN** `helm-cli find --index require --name '*.log' --json` runs with a name-index fixture that lists one file missing from the fixture tree
- **THEN** the JSON reports source `index` for the root, the existing matches as hits, and a stale-entry count of 1

#### Scenario: CLI index status
- **WHEN** `helm-cli find index-status --json` runs with an unavailable name-index fixture
- **THEN** the JSON reports the backend as unavailable with its typed reason and fix sentence
