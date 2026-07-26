## MODIFIED Requirements

### Requirement: Bounded list window query
The frontend API SHALL expose `Query::ListWindow { tab, offset, len }` — addressed by opaque `TabId`, not by path — returning `WindowResult { rows, total, generation, cursor_index }` where `rows.len()` MUST NOT exceed the requested `len`. `Row` SHALL carry `name`, `size`, `is_dir`, `mtime`, `is_symlink`, `is_hidden`, and `selected`. `cursor_index` SHALL be the cursor's position in the current view after sort and filter, and MUST be absent when the cursor's entry is not in the active view. Carrying selection and cursor in the window result is required so a frontend can repaint from a single round trip.

#### Scenario: Window respects len
- **WHEN** a consumer requests `ListWindow` with `len = N`
- **THEN** the returned `WindowResult.rows` contains at most `N` entries

#### Scenario: Generation returned
- **WHEN** a consumer requests `ListWindow`
- **THEN** the result carries the listing's current generation counter

#### Scenario: Window addressed by tab
- **WHEN** two tabs are open on different directories and each is queried by its `TabId`
- **THEN** each result reflects its own tab's directory, with no path disambiguation required

#### Scenario: Selection and cursor ride along
- **WHEN** entries are selected and the cursor is set, then a window covering them is requested
- **THEN** those rows report `selected = true` and `cursor_index` gives the cursor's view position

#### Scenario: Cursor absent when filtered out
- **WHEN** the cursor's entry is excluded by the active filter and a window is requested
- **THEN** `cursor_index` is absent

### Requirement: Command Query Event contract seeded
The API SHALL define serde-serializable `Command`, `Query`, and `Event` types. `Command` SHALL include `Execute { id, args }` for registry-dispatched commands alongside the typed `SetSort { key, direction }` and `SetFilter { pattern }`. `Query` SHALL include `ListWindow`, `Workspace` (pane and tab structure with each tab's path, sort, filter, and counts), and `Commands` (registry enumeration with current bindings). `Event` SHALL include `ListingUpdated { generation, total }`, and every event SHALL carry the pane and tab it originated from. `Command::Navigate` SHALL be implemented rather than returning an unsupported error.

#### Scenario: Types serialize
- **WHEN** seeded Command, Query, and Event values are serialized
- **THEN** serialization succeeds without error

#### Scenario: Sort and filter reachable through API
- **WHEN** a consumer dispatches `SetSort` or `SetFilter` followed by `ListWindow`
- **THEN** the returned window reflects the requested ordering or filtering

#### Scenario: Navigate is implemented
- **WHEN** a consumer dispatches `Command::Navigate` for a valid directory
- **THEN** the addressed tab changes directory instead of returning an unsupported error

#### Scenario: Registry commands dispatch through Execute
- **WHEN** a consumer dispatches `Execute` with a registered command id
- **THEN** the command runs and the effect is visible through a subsequent query

#### Scenario: Events identify their origin
- **WHEN** a listing update occurs in a known tab
- **THEN** the emitted event identifies that pane and tab

## ADDED Requirements

### Requirement: Errors are representable on the wire
`helm-api` SHALL define a serde- and schema-derived `ApiError` conveying what failed, which path or target it concerned, why it failed, and what the user can do next. Core error types MUST be convertible into it, so no failure reaches a frontend as an opaque string.

#### Scenario: Core error converts to a wire error
- **WHEN** a command fails with a typed core error
- **THEN** the consumer receives an `ApiError` carrying the failing target and an actionable reason

#### Scenario: Error survives serialization
- **WHEN** an `ApiError` is serialized and deserialized
- **THEN** the round-tripped value is equal to the original

### Requirement: v2 snapshot bump is explicit
The `helm-api` schema snapshot SHALL be updated in this same change to the v2 shapes (tab addressing, `Execute`, `ApiError`, new queries, tagged events, `Row.selected`, `WindowResult.cursor_index`) per the regression contract; the snapshot test MUST pass against the committed snapshot.

#### Scenario: Snapshot matches v2
- **WHEN** the schema snapshot test runs after this change
- **THEN** it passes, and any later unreviewed shape change fails it

### Requirement: API additions stay transport-neutral
Every API addition MUST be expressible over a socket: no handles, raw pointers, shared memory, or same-process callbacks may appear in `Command`, `Query`, `Event`, or their payloads, and events MUST remain invalidation-shaped so a consumer can recover by re-querying after a missed event. This keeps the post-MVP remote-core topology open.

#### Scenario: Payloads are plain data
- **WHEN** the public API surface is inspected
- **THEN** every command, query, event, and payload type is plain serializable data with no process-local references

#### Scenario: A dropped event is recoverable
- **WHEN** a consumer misses an event and then re-queries the affected tab
- **THEN** the query returns current state, so no state is reachable only through the event stream
