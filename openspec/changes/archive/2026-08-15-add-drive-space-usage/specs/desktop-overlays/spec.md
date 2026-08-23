## MODIFIED Requirements

### Requirement: Locations drive menu overlay

The desktop shell SHALL provide a locations overlay opened when `panel.drive_menu` executes successfully. The overlay MUST list locations from `Query::Locations`, show each mounted location's kind-specific provider glyph, and show known capacity as both an `available free of total` label and a used-space bar. Unknown capacity MUST remain explicit and MUST NOT render a misleading zero-percent or complete bar. The user can confirm a location into the overlay's target pane via `locations.open` and dismiss on Escape or cancel without navigating. Workspace chords MUST NOT reach the workspace while the locations overlay owns focus.

#### Scenario: Alt+F1 opens locations for the left pane

- **WHEN** the user completes the chord bound to `panel.drive_menu` with `pane=left`
- **THEN** the locations overlay is visible and focused for the left pane

#### Scenario: Known capacity renders text and bar

- **WHEN** a location has known total and available bytes
- **THEN** its row shows the provider glyph, human-readable available/total text, and a bar filled by used divided by total

#### Scenario: Unknown capacity is not fabricated

- **WHEN** a location has no capacity data
- **THEN** its row says space is unknown and renders no determinate used-space fill

#### Scenario: Confirming a location navigates the target pane

- **WHEN** the user confirms a location in the overlay
- **THEN** `locations.open` runs with that location id and the overlay's target pane, and the overlay dismisses

#### Scenario: Escape dismisses without navigating

- **WHEN** the locations overlay is open and the user presses Escape
- **THEN** the overlay closes and no `locations.open` runs
