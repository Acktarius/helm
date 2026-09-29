## ADDED Requirements

### Requirement: Find results can be closed for one tab without navigation
The system SHALL expose `find.close_results` with an optional opaque tab ID in the `tab` argument, the same argument name every other tab-addressed command uses. Omission SHALL address the active tab at dispatch; an explicit ID SHALL resolve that exact live tab atomically without changing active-pane focus. The command SHALL remove only its find-results overlay, leaving the live underlying directory session, path, surviving cursor/selection, filter, sort and navigation history intact. It SHALL NOT navigate, reopen the directory, close the tab or cancel the shared search. A live tab already outside results SHALL be a no-op; a missing tab SHALL return a typed error without falling back to the active tab. Resulting queries and quick view SHALL use the underlying directory, with no stale find hit as a file-action target.

#### Scenario: Return without changing history
- **WHEN** a tab with directory state is fed find results and then receives `find.close_results`
- **THEN** its real listing and preserved state are restored with no new listing session or history entry, and the search remains queryable

#### Scenario: Other fed tabs are unaffected
- **WHEN** both panes have fed result views and one explicit tab is closed out of results
- **THEN** the other pane remains fed and the shared session continues unchanged

#### Scenario: Tab movement cannot retarget close
- **WHEN** an addressed tab is moved, becomes inactive or is closed before dispatch
- **THEN** the ID resolves to that tab wherever still live or returns a typed missing-tab error, never operating on its replacement

#### Scenario: Stale overlay without a live session closes
- **WHEN** a tab still has an overlay marker after the shared session was dropped
- **THEN** Close results clears that marker successfully without requiring a live search

#### Scenario: Real entry replaces the hit as the action target
- **WHEN** close-results succeeds while quick view or a file action follows the cursor
- **THEN** those consumers resolve the restored directory cursor and never a retained hit from the closed overlay

### Requirement: Search scope and criteria are explicit shared state
Core SHALL own typed criteria with up to 16 provider-qualified roots, explicit name text/wildcard/exact/regex modes and name/relative-path targets, independent name/content case flags, entry kind, extension groups, inclusive size bounds, modified date range or age, hidden-entry handling, depth and file/folder basename exclusions. Criteria fields SHALL combine with AND, with alternatives inside pattern lists. Omitted legacy arguments SHALL retain their old behavior; contradictory legacy and new flags SHALL fail explicitly. Current/both/selected-folder scope and relative dates SHALL resolve once at submission. Overlapping roots SHALL NOT visit the same provider entry twice. Excluded folders SHALL be pruned before listing. No new directory-link traversal or silent default exclusion SHALL be introduced. Missing required metadata SHALL be reported as skipped. Calendar date ranges SHALL include the last selected day using the recorded timezone's next-day boundary.

#### Scenario: Exclusions avoid traversal across overlapping roots
- **WHEN** a query includes a parent and its descendant and excludes node_modules
- **THEN** each eligible entry is visited once and no excluded folder contents are listed, proven by FakeVfs counters and a CLI product loop

#### Scenario: Selected scope stays fixed
- **WHEN** a selected-folder search starts and pane selection later changes
- **THEN** the running search uses the submitted folder identities, and results retain that scope

#### Scenario: Calendar range crosses daylight saving
- **WHEN** the selected inclusive calendar range includes a timezone offset transition
- **THEN** core uses that zone's day boundaries and includes the final day's entries without assuming 24-hour days

### Requirement: Content coverage is truthful
Content criteria SHALL support contains, does-not-contain and regex with independent case and whole-word matching over bounded UTF-8 reads. A negative hit SHALL require a successful full read without a match. Read/decoding errors, unsupported content and configured scan limits SHALL be skipped/unknown, never negative hits. Counts and paged reasons SHALL distinguish intentional exclusions from incomplete coverage and root failure. Cancellation SHALL remain responsive during reads.

#### Scenario: Unreadable text is not a negative match
- **WHEN** a does-not-contain query encounters an unreadable or invalid UTF-8 file
- **THEN** it reports a skipped reason and never includes that file as a negative match, including through the CLI entry point

#### Scenario: Name-only search does not inspect content
- **WHEN** only name and metadata criteria are submitted
- **THEN** binary content does not cause a skip and no content reads are performed

### Requirement: Search criteria can be saved without running
Core SHALL expose bounded save/list/load/rename/delete operations for versioned structured saved criteria under the documented user configuration root, with a schema and example. Saved searches SHALL be limited to 100 entries and names to 120 UTF-8 bytes. Duplicate names and write failures SHALL be explicit errors. Atomic writes SHALL preserve prior valid data; unknown schemas SHALL be reported without overwrite. Loading SHALL return draft criteria without starting a search. Saved roots SHALL use stable connection identities where applicable and exclude credentials. Recent submitted criteria SHALL be capped at 10 with opt-in recording and clear/disable operations; explicit saves may include content text.

#### Scenario: Saved search round-trip leaves results intact
- **WHEN** a CLI client saves criteria, changes the active search, and loads the saved criteria
- **THEN** the complete criteria round-trip and the active search/results remain unchanged until a new explicit start

#### Scenario: Save failure retains useful state
- **WHEN** a saved-search write fails or a future schema is encountered
- **THEN** prior data and active search remain intact and the caller receives an actionable typed error

### Requirement: Result refinement and inspection preserve hit identity
Core SHALL filter and deterministically sort the complete collected hit set without another filesystem walk, returning bounded windows plus filtered and collected counts. Stable hit/session identities SHALL protect paging, cursor, jump and preview from reordered rows or incoming hits. The discovery-order default SHALL be retained. Preview SHALL use bounded lazy reads for the addressed hit and report changed/unreadable/unsupported files. Legacy index-based commands SHALL retain documented legacy-view semantics or explicitly reject stale versions. Fed-pane restrictions SHALL remain; feeding SHALL use the collected session rather than the current filtered window.

#### Scenario: Refinement reaches hits outside the first window
- **WHEN** more than 50 hits exist and a filter matches only a later hit
- **THEN** that hit appears in the refined window, its stable identity survives sorting and jumping, and no second walk occurs

#### Scenario: Preview response belongs to an old cursor
- **WHEN** the cursor moves before a preview read completes
- **THEN** the late response cannot replace context for the newly highlighted hit
