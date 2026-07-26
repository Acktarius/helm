## ADDED Requirements

### Requirement: Workspace holds two pane columns with independent tab strips
`helm-core` SHALL provide a `Workspace` owning exactly two pane columns (left and right), each owning its own ordered tab strip and an active tab index, plus a workspace-level active side. Each tab SHALL own a `ListingSession`, a cursor, a selection set, and a directory history, so switching tabs restores that tab's full state.

#### Scenario: Each column tracks its own active tab
- **WHEN** the left column's active tab is changed while the right column has two tabs open
- **THEN** the right column's active tab is unchanged

#### Scenario: Switching active side does not change tab state
- **WHEN** the active side is toggled and then toggled back
- **THEN** both columns report the same active tab, cursor, and selection as before

### Requirement: Active side toggles between columns
The workspace SHALL expose a command that moves the active side from one column to the other, and all pane-relative commands SHALL act on the active side unless given an explicit pane.

#### Scenario: Toggle moves focus
- **WHEN** the active side is left and the switch command executes
- **THEN** the active side becomes right

### Requirement: Navigation replaces the tab's listing session
Navigating a tab to a new path SHALL construct a new `ListingSession` for that path and drop the previous one, rather than re-pointing the existing session. Navigation to a nonexistent or unreadable path MUST leave the tab on its current path and return a typed error.

#### Scenario: Navigate changes the tab's path
- **WHEN** a tab at `/a` navigates to `/a/sub`
- **THEN** the tab's reported path is `/a/sub` and its window reflects that directory's contents

#### Scenario: Failed navigation is non-destructive
- **WHEN** a tab at `/a` navigates to a path that does not exist
- **THEN** a typed error is returned and the tab still reports `/a` with its prior contents

### Requirement: Navigation command set
The workspace SHALL implement navigation as named commands covering: enter the directory or archive under the cursor, go to parent, go to root, refresh the pane, swap the two panes, and open the directory under the cursor in the other pane.

#### Scenario: Parent navigation
- **WHEN** the parent command executes on a tab at `/a/b`
- **THEN** the tab navigates to `/a`

#### Scenario: Parent at root is a no-op
- **WHEN** the parent command executes on a tab already at the mount root
- **THEN** the tab remains at the root and no error is raised

#### Scenario: Swap exchanges the columns
- **WHEN** the swap command executes with left at `/a` and right at `/b`
- **THEN** left reports `/b` and right reports `/a`

### Requirement: Per-tab directory history
Each tab SHALL maintain its own back/forward directory history. Navigating pushes the previous path onto the back stack and clears the forward stack; going back moves the current path to the forward stack.

#### Scenario: Back returns to the previous directory
- **WHEN** a tab navigates `/a` → `/b` → back
- **THEN** the tab reports `/a` and `/b` is available on the forward stack

#### Scenario: New navigation clears forward history
- **WHEN** a tab goes back and then navigates to a different path
- **THEN** the forward stack is empty

### Requirement: Tab lifecycle
The workspace SHALL support opening a new tab in a column (duplicating the active tab's path) and closing a tab. Closing the last remaining tab in a column MUST be refused with a typed error rather than leaving the column empty.

#### Scenario: New tab inherits the current path
- **WHEN** a new tab is opened in a column whose active tab is at `/a`
- **THEN** the new tab is at `/a` and becomes the active tab

#### Scenario: Cannot close the last tab
- **WHEN** the close command executes on a column with exactly one tab
- **THEN** a typed error is returned and the tab remains open

### Requirement: Cursor tracks a stable entry
Each tab SHALL track a cursor identifying at most one entry by stable `EntryId`. The cursor MUST remain on the same entry across sort and filter changes when that entry is still in the active view, and MUST be reported as absent when the entry is filtered out.

#### Scenario: Cursor survives a re-sort
- **WHEN** the cursor is on an entry and the sort key changes
- **THEN** the cursor is still on that same entry at its new view position

#### Scenario: Cursor absent when filtered out
- **WHEN** the cursor's entry no longer matches the active filter
- **THEN** the reported cursor index is absent

### Requirement: Workspace event bus republishes tagged events
Because `ListingSession` exposes a single-subscriber event channel, the workspace SHALL own one event bus, pump each tab's session events, and republish them tagged with the originating pane and tab. Consumers SHALL be able to subscribe to the workspace bus without disturbing session-level delivery.

#### Scenario: Events carry their origin
- **WHEN** a listing update occurs in the right column's second tab
- **THEN** the workspace bus emits an event identifying that pane and tab

#### Scenario: Multiple tabs deliver independently
- **WHEN** two tabs in different columns both receive listing updates
- **THEN** the bus emits events for both, each tagged with its own origin

### Requirement: Directory hotlist
The workspace SHALL maintain an in-memory hotlist of named directory shortcuts with commands to add the active tab's path and to navigate the active tab to a hotlist entry. Persistence of the hotlist across restarts is out of scope for this capability.

#### Scenario: Navigate to a hotlist entry
- **WHEN** a hotlist entry pointing at `/a/b` is activated on a tab at `/x`
- **THEN** the active tab navigates to `/a/b`
