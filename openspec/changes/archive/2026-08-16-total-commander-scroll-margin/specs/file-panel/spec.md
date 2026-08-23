## MODIFIED Requirements

### Requirement: The panel keeps the cursor in view
When the core-reported cursor index moves, the file panel SHALL maintain a margin of four full rows above and below the cursor whenever the listing boundaries and viewport height allow it, without inventing a local cursor. The panel SHALL reduce the margin only where a listing boundary or short viewport makes four context rows impossible. A cursor move that remains inside the margin-adjusted safe region MUST NOT change scroll position, and manual scrolling without a cursor change MUST NOT snap back to the cursor.

#### Scenario: Downward navigation scrolls before the bottom edge
- **WHEN** the cursor moves down until fewer than four full rows would remain visible below it
- **THEN** the scroller advances just enough to restore four rows below the cursor when the listing has them

#### Scenario: Upward navigation scrolls before the top edge
- **WHEN** the cursor moves up until fewer than four full rows would remain visible above it
- **THEN** the scroller retreats just enough to restore four rows above the cursor when the listing has them

#### Scenario: Cursor inside the safe region leaves scrollTop alone
- **WHEN** the cursor moves between rows that retain at least four visible context rows in both directions
- **THEN** scrollTop remains unchanged

#### Scenario: Listing boundaries collapse the margin
- **WHEN** the cursor approaches the first or last entry and four context rows do not exist beyond it
- **THEN** scrollTop stays within the listing's legal range and the cursor remains visible

#### Scenario: Short panes keep a valid cursor region
- **WHEN** the viewport cannot fit the cursor row plus eight context rows
- **THEN** the panel reduces the top and bottom margins symmetrically so the cursor row remains visible
