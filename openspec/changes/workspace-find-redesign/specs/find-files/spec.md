## ADDED Requirements

### Requirement: Find results can be closed for one tab without navigation
The system SHALL expose `find.close_results` with an optional opaque `tab_id`. Omission SHALL address the active tab at dispatch; an explicit ID SHALL resolve that exact live tab atomically without changing active-pane focus. The command SHALL remove only its find-results overlay, leaving the live underlying directory session, path, surviving cursor/selection, filter, sort and navigation history intact. It SHALL NOT navigate, reopen the directory, close the tab or cancel the shared search. A live tab already outside results SHALL be a no-op; a missing tab SHALL return a typed error without falling back to the active tab. Resulting queries and quick view SHALL use the underlying directory, with no stale find hit as a file-action target.

#### Scenario: Return without changing history
- **WHEN** a tab with directory state is fed find results and then receives `find.close_results`
- **THEN** its real listing and preserved state are restored with no new listing session or history entry, and the search remains queryable

#### Scenario: Other fed tabs are unaffected
- **WHEN** both panes have fed result views and one explicit tab is closed out of results
- **THEN** the other pane remains fed and the shared session continues unchanged

#### Scenario: Tab movement cannot retarget close
- **WHEN** an addressed tab is moved, becomes inactive or is closed before dispatch
- **THEN** the ID resolves to that tab wherever still live or returns a typed missing-tab error, never operating on its replacement

#### Scenario: Stale overlay without a live session closes
- **WHEN** a tab still has an overlay marker after the shared session was dropped
- **THEN** Close results clears that marker successfully without requiring a live search

#### Scenario: Real entry replaces the hit as the action target
- **WHEN** close-results succeeds while quick view or a file action follows the cursor
- **THEN** those consumers resolve the restored directory cursor and never a retained hit from the closed overlay
