## MODIFIED Requirements

### Requirement: Workspace holds two pane columns with independent tab strips
`helm-core` SHALL provide a `Workspace` owning exactly two pane columns (left and right), each owning its own ordered tab strip and an active tab index, plus a workspace-level active side. Each tab SHALL own a typed route and bounded route history. A live File route SHALL own a `ListingSession`, cursor and selection. Network catalogue and Server routes SHALL own their catalogue cursor and query state without a fake file listing. A Trash route SHALL own its trash inventory session, row cursor and selection by item key, without a fake file listing. A Trash route is session-scoped and is not persisted. Switching tabs SHALL restore the route's full state.

#### Scenario: Each column tracks its own active tab
- **WHEN** the left column's active tab is changed while the right column has two tabs open
- **THEN** the right column's active tab is unchanged

#### Scenario: Switching active side does not change tab state
- **WHEN** the active side is toggled and then toggled back
- **THEN** both columns report the same active tab, cursor, and selection as before

#### Scenario: Trash tab keeps its own selection
- **WHEN** two Trash rows are selected in the left tab, the user switches to another tab and then back
- **THEN** the same two rows are selected and no File listing was created for the Trash tab
