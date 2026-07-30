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
Write operations SHALL NOT be reachable from this shell. The bindings for copy, move, rename and make-directory now resolve in core and an operation engine now stands behind them, so the blocker is no longer a missing engine — it is the missing queue UI, which arrives in Phase 3B.

The shell SHALL refuse to dispatch a file operation command, and the refusal SHALL be structural rather than a matter of the frontend choosing not to send one.

Shipping inert buttons that look live is worse than shipping none: a user who believes F5 copied something has lost data they think they have. The inverse is now equally true. A shell that *starts* a job it cannot show progress for, and that parks on a conflict it cannot display, has begun modifying the filesystem behind a window that shows none of it — and a parked job is indistinguishable from a finished one when nothing renders either.

#### Scenario: A write binding does not silently appear to work
- **WHEN** a write-operation binding is pressed
- **THEN** nothing is modified on disk, and the shell does not present the action as having succeeded

#### Scenario: The refusal is enforced, not merely intended
- **WHEN** a file operation command is dispatched through the shell's bridge by any route
- **THEN** it is refused before reaching the engine, and no job is submitted

#### Scenario: The condition that lifts the restriction is recorded
- **WHEN** the guard is inspected
- **THEN** it names the queue UI in Phase 3B as what must exist first, rather than leaving the restriction unexplained

### Requirement: The shell consumes events by subscription, not by polling
The shell SHALL obtain its events through an owned subscription that it pumps on its own thread, and SHALL NOT poll the workspace on a timer to drain them.

The polling loop it previously ran existed only because the event channel could not be moved off the workspace's borrow, recorded as a finding at the time. The workspace now offers a movable subscription, and leaving the workaround in place would mean carrying the cost of a problem that no longer exists — while `ARCHITECTURE.md` avoids polling everywhere else.

#### Scenario: No timed drain remains
- **WHEN** the shell's event path is inspected
- **THEN** it waits on a subscription and contains no interval-driven drain of the workspace

#### Scenario: A change still reaches the panel
- **WHEN** a watched directory changes underneath a pane
- **THEN** the panel refreshes, as it did under the polling loop

#### Scenario: Events and commands do not block each other
- **WHEN** the shell is waiting for its next event
- **THEN** a command or query dispatched from the UI still runs without waiting for an event to arrive

