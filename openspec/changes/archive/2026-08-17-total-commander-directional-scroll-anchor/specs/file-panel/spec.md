## MODIFIED Requirements

### Requirement: The panel keeps the cursor in view
When the core-reported cursor index moves within the same listing, the file panel SHALL keep the cursor at the leading four-row boundary for its movement direction whenever listing boundaries and viewport height allow it, without inventing a local cursor. Downward movement SHALL leave four full rows visible below the cursor; upward movement SHALL leave four full rows visible above it. Every landed cursor projection during repeated movement SHALL keep the same directional distance, and the first landed projection after a direction reversal SHALL use the new direction's boundary. The panel SHALL reduce the margin only where a listing boundary or short viewport makes four context rows impossible. Initial or changed-listing projections SHALL use minimum-movement reveal, and manual scrolling without a cursor change MUST NOT snap back to the cursor.

#### Scenario: Repeated downward navigation stays at the bottom boundary
- **WHEN** consecutive cursor projections move downward where four later rows exist
- **THEN** every landed cursor row remains exactly four full rows above the viewport bottom

#### Scenario: Repeated upward navigation stays at the top boundary
- **WHEN** consecutive cursor projections move upward where four earlier rows exist
- **THEN** every landed cursor row remains exactly four full rows below the viewport top

#### Scenario: Direction reversal reanchors immediately
- **WHEN** the cursor reverses from downward to upward movement or from upward to downward movement
- **THEN** the first landed cursor projection uses the new direction's four-row boundary when listing bounds allow it

#### Scenario: Listing boundaries collapse the margin
- **WHEN** the cursor approaches the first or last entry and four context rows do not exist beyond it
- **THEN** scrollTop stays within the listing's legal range and the cursor remains visible

#### Scenario: Short panes keep a valid cursor region
- **WHEN** the viewport cannot fit the cursor row plus eight context rows
- **THEN** the panel reduces the top and bottom directional margins symmetrically so the cursor row remains visible

#### Scenario: Non-directional projection uses minimum movement
- **WHEN** an initial or changed-listing projection has no preceding cursor movement in the same listing
- **THEN** the panel reveals the cursor without forcing it to either directional boundary when it is already safely visible

#### Scenario: Manual scroll with unchanged cursor remains stable
- **WHEN** a bounded window refresh reports the same cursor in the same listing after manual scrolling
- **THEN** scrollTop remains at the manual position
