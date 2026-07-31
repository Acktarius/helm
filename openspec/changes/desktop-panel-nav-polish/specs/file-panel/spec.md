## ADDED Requirements

### Requirement: The panel keeps the cursor in view
When the core-reported cursor index moves outside the visible viewport, the file panel SHALL adjust its scroll position so that cursor row is visible (reveal), without inventing a local cursor. Scrolling that stays within the already-visible range MUST NOT force a jump.

#### Scenario: Cursor below the viewport scrolls down
- **WHEN** the cursor index advances past the last fully visible row
- **THEN** the scroller's scrollTop increases so that row is within the viewport

#### Scenario: Cursor already visible leaves scrollTop alone
- **WHEN** the cursor moves between two rows that are both fully visible
- **THEN** scrollTop is unchanged by that cursor move

### Requirement: Cursor-only updates do not remount the panel from a workspace refetch
Moving the cursor or toggling selection SHALL update the rendered window without requiring a full workspace resource remount. Path-changing and listing-mutating commands MAY still refresh the workspace snapshot.

#### Scenario: Arrow-key cursor move refreshes rows without remounting the shell layout
- **WHEN** the user presses Down and core advances the cursor
- **THEN** the panel shows the new cursor row and does not recreate the pane chrome solely to apply that update
