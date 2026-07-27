# file-panel Specification

## Purpose
TBD - created by archiving change phase-2b-i-desktop-shell. Update Purpose after archive.
## Requirements
### Requirement: The panel reads a bounded window, never a directory
The file panel SHALL request only the rows it can display plus a bounded overscan, via `Query::ListWindow`, and SHALL re-request as the viewport moves. The number of rows crossing the IPC boundary MUST be a function of viewport size, never of directory size.

Virtualizing only the DOM while transferring a whole directory would satisfy the eye and miss the point: ADR-0002 bounds the *transfer*, because a 100k-entry directory and a 10-entry one must cost the frontend the same.

#### Scenario: A large directory transfers no more than a small one
- **WHEN** the panel displays a directory of 100,000 entries and one of 10, at the same viewport size
- **THEN** the number of rows requested per query is the same in both cases

#### Scenario: Scrolling re-queries rather than growing the window
- **WHEN** the user scrolls through a large directory
- **THEN** each query requests a window of bounded size, and the rendered node count stays bounded

### Requirement: Events invalidate; the panel re-queries
The panel SHALL treat `ListingUpdated` as an instruction to re-query, and MUST NOT accept row content over the event channel. A missed event MUST be recoverable by re-querying.

#### Scenario: A directory change refreshes the panel
- **WHEN** a watched directory changes while the panel is displaying it
- **THEN** the panel re-queries and renders the new content

#### Scenario: A missed event is recoverable
- **WHEN** the panel misses an event and subsequently re-queries
- **THEN** it renders current state, with nothing reachable only through the event stream

### Requirement: Two panes, tabs, and one active pane
The panel layer SHALL render two panes, each with its own tab set, and exactly one active pane at a time. Panes and tabs SHALL be addressed by the opaque identifiers the API uses, never by path.

#### Scenario: The active pane receives commands
- **WHEN** a navigation command is dispatched
- **THEN** it applies to the active pane's active tab, and the other pane is unaffected

#### Scenario: Switching panes changes the target
- **WHEN** the user switches the active pane and dispatches the same command again
- **THEN** it applies to the newly active pane

#### Scenario: Tabs are independent
- **WHEN** one tab navigates to a different directory
- **THEN** the other tabs' directories, cursors and selections are unchanged

### Requirement: The cursor and selection render what core holds
The panel SHALL render cursor position and per-entry selection from the state core reports, and SHALL NOT compute either locally.

#### Scenario: Selection rendered matches core
- **WHEN** entries are selected through the selection commands
- **THEN** the rows the panel marks as selected are exactly those core reports as selected

#### Scenario: The cursor survives a sort
- **WHEN** the sort order changes
- **THEN** the cursor still marks the same entry, as core reports it

### Requirement: The panel is a navigator, not yet a file manager
Write operations SHALL NOT be reachable from this shell. Bindings for copy, move, delete and rename resolve in core but have no engine behind them until Phase 3A-ii.

Shipping inert buttons that look live is worse than shipping none: a user who believes F5 copied something has lost data they think they have.

#### Scenario: A write binding does not silently appear to work
- **WHEN** a write-operation binding is pressed
- **THEN** nothing is modified on disk, and the shell does not present the action as having succeeded

