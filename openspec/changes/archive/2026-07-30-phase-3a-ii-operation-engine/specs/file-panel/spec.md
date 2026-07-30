## MODIFIED Requirements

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

## ADDED Requirements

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
