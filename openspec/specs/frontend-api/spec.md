# frontend-api Specification

## Purpose
TBD - created by archiving change phase-0-bedrock. Update Purpose after archive.
## Requirements
### Requirement: Bounded list window query
The frontend API SHALL expose `Query::ListWindow { tab, offset, len }` — addressed by opaque `TabId`, not by path — returning `WindowResult { rows, total, generation, cursor_index, complete }` where `rows.len()` MUST NOT exceed the requested `len`. `Row` SHALL carry `name`, `size`, `is_dir`, `mtime`, `is_symlink`, `is_hidden`, and `selected`. `cursor_index` SHALL be the cursor's position in the current view after sort and filter, and MUST be absent when the cursor's entry is not in the active view. `complete` SHALL report whether the owning tab's enumeration has finished landing every entry, so a consumer with no in-process handle to poll (a remote frontend has no local `ListingSession`) can still tell whether the window may still grow or reorder. Carrying selection, cursor, and completion in the window result is required so a frontend can repaint (and know whether to expect more) from a single round trip.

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

#### Scenario: Completion flag reflects streaming state
- **WHEN** a tab's enumeration is still landing batches and `ListWindow` is requested
- **THEN** `complete` is `false`; once the stream ends, a later `ListWindow` for the same tab reports `complete = true`

### Requirement: Command Query Event contract seeded
The API SHALL define serde-serializable `Command`, `Query`, and `Event` types. `Command` SHALL include `Execute { id, args }` for registry-dispatched commands alongside the typed `SetSort { key, direction }` and `SetFilter { pattern }`. `Query` SHALL include `ListWindow`, `Workspace` (pane and tab structure with each tab's path, sort, filter, and counts), `Commands { query }` (registry enumeration, optionally narrowed by a fuzzy subsequence query over ids/titles, where each entry's `bindings` is EVERY chord that command is currently bound at in the active keymap — not a single representative chord — so a consumer never has to hold its own keymap to render bindings correctly), and `ResolveChord { sequence }` (resolves a chord sequence against the active keymap). `Event` SHALL include `ListingUpdated { generation, total }`, and every event SHALL carry the pane and tab it originated from. `Command::Navigate` SHALL be implemented rather than returning an unsupported error.

`ListWindow`, `Workspace`, and `Hotlist` are workspace-scoped and MUST be rejected with a typed `NoWorkspace` error when dispatched without a live workspace. `Commands` and `ResolveChord` are workspace-independent (registry metadata and keymap resolution depend on neither a workspace nor any open directory) and MUST be answerable with no workspace at all — a consumer that only needs the command catalog or chord resolution (e.g. a command palette warming up before any workspace exists) MUST NOT be forced to open one first.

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

#### Scenario: Commands query narrows by fuzzy subsequence
- **WHEN** a consumer dispatches `Commands` with a fuzzy `query` matching a subset of registered commands
- **THEN** the result contains strictly fewer entries than an unqueried `Commands` request, and includes every command the query matches

#### Scenario: Commands reports every bound chord, not one
- **WHEN** a consumer dispatches `Commands` and a returned command is bound at more than one chord in the active keymap
- **THEN** `bindings` lists every one of those chords, sorted deterministically; a command bound at no chord reports an empty list, never a list containing an empty string

#### Scenario: Commands and ResolveChord need no workspace
- **WHEN** a consumer dispatches `Commands` or `ResolveChord` with no live workspace
- **THEN** the query succeeds and answers normally, never requiring a workspace to have been opened first

#### Scenario: Workspace-scoped queries require a workspace
- **WHEN** a consumer dispatches `ListWindow`, `Workspace`, or `Hotlist` with no live workspace
- **THEN** the query fails with a `NoWorkspace` error rather than answering with default or empty data

#### Scenario: Events identify their origin
- **WHEN** a listing update occurs in a known tab
- **THEN** the emitted event identifies that pane and tab

### Requirement: Schema snapshot guard
The public API surface MUST be guarded by a committed JSON Schema snapshot test. Any shape change SHALL fail CI until the snapshot is explicitly updated in the same change.

#### Scenario: Schema drift fails tests
- **WHEN** a public API field is renamed without updating the snapshot
- **THEN** the schema snapshot test fails

### Requirement: v1 snapshot bump is explicit
The `helm-api` schema snapshot SHALL be updated in this same change to the v1 shapes (per the regression contract); the snapshot test MUST pass against the committed snapshot.

#### Scenario: Snapshot matches v1
- **WHEN** the schema snapshot test runs after this change
- **THEN** it passes, and any later unreviewed shape change fails it

### Requirement: Errors are representable on the wire
`helm-api` SHALL define a serde- and schema-derived `ApiError` conveying what failed, which path or target it concerned, why it failed, and what the user can do next. Core error types MUST be convertible into it, so no failure reaches a frontend as an opaque string.

#### Scenario: Core error converts to a wire error
- **WHEN** a command fails with a typed core error
- **THEN** the consumer receives an `ApiError` carrying the failing target and an actionable reason

#### Scenario: Error survives serialization
- **WHEN** an `ApiError` is serialized and deserialized
- **THEN** the round-tripped value is equal to the original

### Requirement: Chord resolution reachable over the wire
The API SHALL expose `Query::ResolveChord { sequence }`, resolving a chord sequence (one or more chord strings, fed in order) against the active keymap and answering with a `ChordResolution` modeling the same three outcomes the core resolver distinguishes: `Command { id, args }`, `Pending` (a proper prefix of a longer binding — more input could still complete it), and `Unbound` (no binding, complete or pending, matches). `Pending` MUST NOT be collapsed into `Unbound`: a frontend driving multi-key prefix chords needs to tell "no such binding" apart from "a real binding could still complete with one more key," and collapsing the two would make multi-key chords unusable over the wire even though the keymap layer itself supports them. Before this requirement, the keymap capability's "a frontend forwards keys; it MUST NOT map them to behavior itself" rule had no query to satisfy it with over a real transport.

#### Scenario: A chord resolves to its command
- **WHEN** a consumer dispatches `ResolveChord` with a sequence that completes a binding
- **THEN** the result is `ChordResolution::Command` naming that binding's command id

#### Scenario: A prefix chord reports pending, not unbound
- **WHEN** a consumer dispatches `ResolveChord` with a sequence that is a proper prefix of a longer binding
- **THEN** the result is `ChordResolution::Pending`, distinctly from `ChordResolution::Unbound`

#### Scenario: An unbound chord reports unbound without failing
- **WHEN** a consumer dispatches `ResolveChord` with a sequence matching no binding, complete or pending
- **THEN** the result is `ChordResolution::Unbound` and the dispatch itself succeeds

### Requirement: v2 snapshot bump is explicit
The `helm-api` schema snapshot SHALL be updated in this same change to the v2 shapes (tab addressing, `Execute`, `ApiError`, new queries, tagged events, `Row.selected`, `WindowResult.cursor_index`, `WindowResult.complete`, `Commands.query`, `CommandInfo.bindings`, `ResolveChord`/`ChordResolution`, `ApiErrorKind::NoWorkspace`) per the regression contract; the snapshot test MUST pass against the committed snapshot.

#### Scenario: Snapshot matches v2
- **WHEN** the schema snapshot test runs after this change
- **THEN** it passes, and any later unreviewed shape change fails it

### Requirement: API additions stay transport-neutral
Every API addition MUST be expressible over a socket: no handles, raw pointers, shared memory, or same-process callbacks may appear in `Command`, `Query`, `Event`, or their payloads, and events MUST remain invalidation-shaped so a consumer can recover by re-querying after a missed event. This keeps the post-MVP remote-core topology open.

This now has a second, in-process consumer that could tempt a shortcut. A desktop shell shares an address space with core, so passing a handle or a callback across the boundary would work — and would silently foreclose the remote-core topology while every test still passed. **An addition made for the desktop shell is held to exactly the same rule as one made for a socket**, and the shell's proximity to core is never a reason to relax it.

#### Scenario: Payloads are plain data
- **WHEN** the public API surface is inspected
- **THEN** every command, query, event, and payload type is plain serializable data with no process-local references

#### Scenario: A dropped event is recoverable
- **WHEN** a consumer misses an event and then re-queries the affected tab
- **THEN** the query returns current state, so no state is reachable only through the event stream

#### Scenario: An in-process frontend gets no shortcut
- **WHEN** an API addition is made to serve the desktop shell
- **THEN** it carries plain data only, with no same-process handle or callback, and the snapshot guard records it like any other addition

