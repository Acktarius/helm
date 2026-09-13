## MODIFIED Requirements

### Requirement: Workspace holds two pane columns with independent tab strips
`helm-core` SHALL provide a `Workspace` owning exactly two pane columns (left and right), each owning its own ordered tab strip and an active tab index, plus a workspace-level active side. Each tab SHALL own a typed route and bounded route history. A live File route SHALL own a `ListingSession`, cursor and selection; Network catalogue and Server routes SHALL own their catalogue cursor and query state without a fake file listing. Switching tabs SHALL restore the route's full state.

#### Scenario: Each column tracks its own active tab
- **WHEN** the left column's active tab is changed while the right column has two tabs open
- **THEN** the right column's active tab is unchanged

#### Scenario: Switching active side does not change tab state
- **WHEN** the active side is toggled and then toggled back
- **THEN** both columns report the same active tab, cursor, and selection as before

### Requirement: Per-tab directory history
Each tab SHALL maintain its own back/forward typed-route history, including File, Network and Server routes. Navigating pushes the previous route onto the back stack and clears the forward stack; going back moves the current route to the forward stack. Each stack SHALL be bounded: when a push would exceed the bound, the oldest entry is dropped. The bound exists because an unbounded stack is a memory leak proportional to navigation count (finding F76, measured by the nav-leak soak scenario at ~6-7KB retained per navigation including session-persist amplification); it SHALL be large enough that no interactive back/forward workflow observes the truncation.

#### Scenario: Back returns to the previous directory
- **WHEN** a tab navigates `/a` → `/b` → back
- **THEN** the tab reports `/a` and `/b` is available on the forward stack

#### Scenario: New navigation clears forward history
- **WHEN** a tab goes back and then navigates to a different path
- **THEN** the forward stack is empty

#### Scenario: History is bounded
- **WHEN** a tab navigates more times than the history bound
- **THEN** the back stack holds exactly the bound's most recent entries, the oldest having been dropped, and memory attributable to history does not grow further with continued navigation

### Requirement: Tab lifecycle
The workspace SHALL support opening a new tab in a column (duplicating the active tab's typed route) and closing a tab. Closing the last remaining tab in a column MUST be refused with a typed error rather than leaving the column empty.

The close command SHALL accept an optional explicit tab id: named, it closes that tab in whichever column holds it (active or not) and MUST refuse an unknown id with a typed error; omitted, it closes the active pane's active tab. The workspace SHALL also provide a close-others command that closes every tab in the active column except the active one; it MUST be infallible (the active tab is kept, so the never-empty invariant holds) and MUST NOT touch the other column.

#### Scenario: New tab inherits the current path
- **WHEN** a new tab is opened in a column whose active tab is at `/a`
- **THEN** the new tab is at `/a` and becomes the active tab

#### Scenario: Cannot close the last tab
- **WHEN** the close command executes on a column with exactly one tab
- **THEN** a typed error is returned and the tab remains open

#### Scenario: Close a tab by id
- **WHEN** the close command executes naming a background tab's id
- **THEN** that tab is closed and the active tab and active pane are unchanged

#### Scenario: Close other tabs
- **WHEN** the close-others command executes on a column with three tabs
- **THEN** only the active tab remains and the other column is untouched

#### Scenario: Duplicate a catalogue tab
- **WHEN** a new tab is opened while the active tab shows a Server route
- **THEN** it inherits that route without creating a file listing or modifying the original tab

### Requirement: Cursor tracks a stable entry
Each live File route SHALL track a cursor identifying at most one entry by stable `EntryId`. The cursor MUST remain on the same entry across sort and filter changes when that entry is still in the active view, and MUST be reported as absent when the entry is filtered out.

#### Scenario: Cursor survives a re-sort
- **WHEN** the cursor is on an entry and the sort key changes
- **THEN** the cursor is still on that same entry at its new view position

#### Scenario: Cursor absent when filtered out
- **WHEN** the cursor's entry no longer matches the active filter
- **THEN** the reported cursor index is absent

## ADDED Requirements

### Requirement: Catalogue routes cannot operate on hidden file selections
Core SHALL make file-only actions unavailable on Network/Server routes, including copy/move/delete, viewer/editor, file drag/drop and file-specific queries. Existing file behavior SHALL remain unchanged on File routes. Typed primary open, route Back/Forward, tab lifecycle, filtering and row menus SHALL remain available. Asynchronous browse/open SHALL capture pane, tab and route generation and refuse stale navigation.

#### Scenario: No stale copy
- **WHEN** a File route had selected files before the tab enters Network and F5 executes
- **THEN** core refuses the file action and no job or file effect occurs

#### Scenario: Browse then file then back
- **WHEN** a user enters an SMB server, opens a share and goes Back
- **THEN** the server route and its cursor are restored without corrupting sibling tabs

#### Scenario: Late open
- **WHEN** the user navigates away while an existing share-open command is pending
- **THEN** a successful late mount updates known locations but does not replace the new route

### Requirement: Network routes restore without filesystem resolution
Versioned Network and Server routes SHALL restore their catalogue/query intent and bounded route history without opening a filesystem path, triggering authentication or automatically enumerating shares. Local File fallback rules SHALL remain intact; remote File restore SHALL follow the workspace restore requirement.

#### Scenario: Network restart
- **WHEN** a session is saved with Network on the right and a local File tab on the left
- **THEN** restart restores both route types without a fake network directory or OS sign-in
