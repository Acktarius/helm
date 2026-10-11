## ADDED Requirements

### Requirement: Conflict resolution can fence the displayed live observation
`Command::ResolveConflict` SHALL accept optional nullable `expected_generation` from the displayed `JobInfo`. When supplied as a number, the engine SHALL check that generation and AwaitingDecision under the SAME jobs lock that installs the one-shot or apply-to-all decision. A changed observation SHALL refuse before changing parked facts, state or policy. Omitted/null values retain legacy current-park resolution. This additive field SHALL be reflected in the public schema and desktop generated types; it is a live same-process observation fence, not a durable/restart CAS token or issue identity.

#### Scenario: Another consumer advances the job after a successful precheck
- **WHEN** a client has checked the displayed generation, another consumer resolves it and the worker reaches another conflict before resolution takes the jobs lock
- **THEN** the old numeric generation refuses, the new conflict stays parked and exact destination bytes survive

#### Scenario: Fresh observed choice uses the ordinary engine
- **WHEN** a current numeric generation accompanies Rename with apply-to-all
- **THEN** the engine completes real renamed destination files with exact source bytes while retaining existing destinations and source files

#### Scenario: Legacy and current-process limits stay explicit
- **WHEN** an old client omits expected_generation or sends null
- **THEN** ordinary current-conflict semantics and apply_to_all defaults remain, and no restart/durable-CAS protection is claimed

### Requirement: Destructive chosen scopes cross as bounded plain data
The API SHALL expose read-only `Query::ChosenScope`, returning a plain `ChosenScope` with pane, tab and source ownership without changing marks or cursor. Directory ownership SHALL include listing source, generation, enumeration epoch and selection revision, plus an object token only when the cursor is chosen. Fed-Find ownership SHALL include the search source and immutable discovery hit under the fed cursor; it MUST NOT capture hidden directory marks instead. Captures SHALL contain no selected path, ID or token arrays and require no persisted intent store. Shared schema and registered argument snapshots and generated desktop types SHALL agree on this additive contract.

#### Scenario: Large selections have bounded capture payloads
- **WHEN** a client captures many selected files
- **THEN** only bounded ownership crosses the wire, and confirmation text retains core's existing small-path-list or count/common-folder summary

#### Scenario: CLI drives the same contract
- **WHEN** a CLI workspace reads `query-api "ChosenScope"` and supplies that capture to ordinary `exec file.trash` or `exec file.delete_permanent`
- **THEN** changed ownership produces a typed refusal with no destructive job or changed surviving bytes, while a valid capture executes through the ordinary engine

#### Scenario: Additive compatibility is explicit
- **WHEN** a caller omits capture and sends null, an empty object or confirmed-only arguments
- **THEN** historical current-selection semantics remain; a supplied malformed or stale capture never falls back to them

### Requirement: Find rename reuses bounded public ownership
Clients SHALL capture fed Find rename through existing `Query::ChosenScope` and send its Find scope as `find_capture` on ordinary `file.rename`. No new query, native name/path array or intent store SHALL be required. Registry schema SHALL describe the optional field; the public API schema remains compatible. Rename SHALL address the captured hit even when the cursor moves within the same session, while destructive chosen-set capture retains its separate cursor-ownership rule.

#### Scenario: Headless captured rename proves exact bytes
- **WHEN** the real CLI workspace captures a hit, moves its Find cursor and renames with `find_capture`
- **THEN** the originally captured hit moves within its own parent, exact destination bytes match and underlying selection survives; a replaced session refuses without a job
