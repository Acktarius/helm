## MODIFIED Requirements

### Requirement: Workspace event bus republishes tagged events
Because `ListingSession` exposes a single-subscriber event channel, the workspace SHALL own one event bus, pump each tab's session events, and republish them tagged with the originating pane and tab. The bus SHALL also carry the operation engine's job events, so that a consumer has **one** stream to follow and one place to resume from.

Subscription SHALL yield an **owned handle that can be moved to another thread** and that does not borrow the workspace. A consumer SHALL be able to hold the workspace shared and pump events concurrently.

The previous shape returned a borrowed, non-`Sync`, non-cloneable receiver, which permitted a consumer to share the workspace or to pump its events but never both — a command could not run while a subscriber waited. A command-line consumer that owns the workspace on one thread does not notice; a graphical one is forced into a polling loop, and the serve loop ADR-0004 describes cannot be written at all.

#### Scenario: Events carry their origin
- **WHEN** a listing update occurs in the right column's second tab
- **THEN** the workspace bus emits an event identifying that pane and tab

#### Scenario: Multiple tabs deliver independently
- **WHEN** two tabs in different columns both receive listing updates
- **THEN** the bus emits events for both, each tagged with its own origin

#### Scenario: A subscription outlives the borrow that created it
- **WHEN** a subscription is taken and moved onto another thread
- **THEN** it continues to receive events while commands and queries run against the workspace on the original thread

#### Scenario: Events are pumped without polling
- **WHEN** a consumer waits on its subscription for the next event
- **THEN** it blocks until one arrives without holding any lock that would prevent a command or query from running

#### Scenario: Job events share the stream
- **WHEN** an operation job changes state while a listing update also occurs
- **THEN** both reach the same subscription, in one ordered stream

## ADDED Requirements

### Requirement: The workspace holds the operation engine
The workspace SHALL own a handle to the operation engine, so that a registered command can read the state it needs — the active pane, the other pane's directory, the current selection — and submit a job from it.

The engine SHALL NOT be given access to the workspace. It receives a plan and reports outcomes; which entries were selected and where the other pane is pointing are not its concerns, and keeping them out is what lets the engine be tested without a workspace at all.

#### Scenario: A copy command reads the panes and submits a job
- **WHEN** entries are selected in the active pane and the copy command is dispatched
- **THEN** a job is submitted whose sources are those entries and whose destination is the other pane's directory

#### Scenario: The engine is independent of the workspace
- **WHEN** the engine's public surface is inspected
- **THEN** it names no workspace, pane, tab or selection type

#### Scenario: A dispatch with nothing selected is refused clearly
- **WHEN** a file operation command is dispatched with no selection and no entry under the cursor
- **THEN** it returns a typed error naming the reason, and no job is submitted
