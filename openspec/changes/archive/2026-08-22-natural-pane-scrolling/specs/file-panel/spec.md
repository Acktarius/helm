## MODIFIED Requirements

### Requirement: The panel keeps the cursor in view
When the core-reported cursor index moves within the same listing, the file panel SHALL keep the viewport fixed while the cursor remains inside a symmetric one-row safe region. When the cursor crosses that region, the panel SHALL move by only the minimum distance needed to leave one full row visible beyond the cursor in its direction of travel, whenever the listing boundary and viewport height allow it. A one-row cursor move MUST NOT move the viewport by more than one row or in the opposite direction. Reversing direction while the cursor remains in the safe region MUST NOT move the viewport. The panel SHALL reduce the margin only where a listing boundary or short viewport makes one context row impossible. Initial or changed-listing projections SHALL use the same minimum-movement rule, and manual scrolling without a cursor change MUST NOT snap back to the cursor. Keyboard cursor following MUST be immediate rather than animated.

#### Scenario: Cursor moves freely inside the safe region
- **WHEN** the core cursor moves to another row with at least one full visible row above and below it
- **THEN** the panel leaves scrollTop unchanged

#### Scenario: Downward navigation follows by minimum movement
- **WHEN** a one-row downward cursor move crosses the bottom one-row safe edge and a later row exists
- **THEN** scrollTop increases by exactly one row and leaves one full row below the cursor

#### Scenario: Upward navigation follows by minimum movement
- **WHEN** a one-row upward cursor move crosses the top one-row safe edge and an earlier row exists
- **THEN** scrollTop decreases by exactly one row and leaves one full row above the cursor

#### Scenario: Direction reversal does not reanchor the viewport
- **WHEN** the cursor reverses direction by one row while remaining inside the safe region
- **THEN** scrollTop remains unchanged and the viewport does not jump opposite to the cursor

#### Scenario: Listing boundaries collapse the margin
- **WHEN** the cursor approaches the first or last entry and one context row does not exist beyond it
- **THEN** scrollTop stays within the listing's legal range and the cursor remains visible

#### Scenario: Short panes keep a valid cursor region
- **WHEN** the viewport cannot fit the cursor row plus two context rows
- **THEN** the panel reduces the top and bottom margins symmetrically so the cursor row remains visible

#### Scenario: Changed listing uses minimum movement
- **WHEN** an initial or changed-listing projection reports a cursor
- **THEN** the panel reveals that cursor with minimum movement rather than forcing it to a fixed anchor

#### Scenario: Manual scroll with unchanged cursor remains stable
- **WHEN** a bounded window refresh reports the same cursor in the same listing after manual scrolling
- **THEN** scrollTop remains at the manual position

#### Scenario: Keyboard following is immediate
- **WHEN** rapid or held Arrow input produces successive core cursor projections
- **THEN** each required viewport adjustment is applied directly without a queued scroll animation
