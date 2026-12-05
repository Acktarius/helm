## MODIFIED Requirements

### Requirement: Workspace event bus republishes tagged events
Because `ListingSession` exposes a single-subscriber event channel, the workspace SHALL own one event bus, pump each tab's session events, and republish them tagged with the originating pane and tab. The bus SHALL also carry the operation engine's job events and the folder tree's `FolderTreeChanged` invalidations tagged with their tree view, so that a consumer has **one** stream to follow and one place to resume from.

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

#### Scenario: Tree invalidations share the stream
- **WHEN** a folder tree node finishes loading while a listing update also occurs
- **THEN** both reach the same subscription, the tree event tagged with its view and new generation

### Requirement: Parent out of archive root unmounts when unused
When the parent command navigates from an archive mount root to the archive’s parent directory, the workspace SHALL unmount that archive prefix if no tab’s current path remains under it. Folder tree nodes under the archive SHALL NOT count as a use: when the mount is removed, the tree store SHALL drop those nodes and every view SHALL stop showing them.

#### Scenario: Parent from archive root unmounts
- **WHEN** a single tab is at a mounted archive root and parent executes
- **THEN** the tab navigates to the archive’s parent directory and the archive mount is removed

#### Scenario: Nested leave keeps outer mount
- **WHEN** a tab leaves an inner archive mount while another path still uses the outer archive mount
- **THEN** the outer mount remains registered

#### Scenario: Tree nodes do not keep an archive mounted
- **WHEN** a shared tree shows expanded folders inside `/data/backup.zip` and the only tab in that archive goes to its parent
- **THEN** the archive mount is removed, the tree no longer shows `backup.zip` or its folders, and no list call reaches the archive provider afterwards
