## MODIFIED Requirements

### Requirement: Row density modes
Following the September 7 2026 pane-redesign correction, the frontend SHALL support compact 22px, default 27px and comfortable 33px rows selected by data-density (absent means default). Density SHALL repick only row geometry; icon size SHALL remain the independent ui.icon_size axis, with small/medium/large 14/16/20px nominal icons clamped within the row. Path-strip glyphs SHALL use a separate chrome-icon token so listing icon size cannot inflate breadcrumbs. The virtualizer SHALL derive height from the token, remeasure on density changes and retain cursor visibility. Persisted density and icon size SHALL apply before first render.

#### Scenario: Density re-picks the row grid
- **WHEN** compact density is selected
- **THEN** rows and virtual window arithmetic use 22px while the independent icon-size choice remains unchanged.

#### Scenario: Runtime density change
- **WHEN** density changes while the shell is running
- **THEN** rows resize without restart and cursor visibility is retained.

#### Scenario: No duplicated row-height constant
- **WHEN** panel source is inspected
- **THEN** row height comes from the shared CSS token rather than a second JS literal.

#### Scenario: Large icons do not grow compact rows
- **WHEN** large icons are selected with compact density
- **THEN** icons clamp inside 22px rows without re-enumeration or column misalignment.
