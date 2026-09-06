## MODIFIED Requirements

### Requirement: Night Helm signature theme
tokens.css SHALL ship night-helm and light at the approved workspace refresh values measured from design/workspace-refresh/night-workspace.png and daylight-workspace.png under VISUAL-CONTRACT.md, replacing Mk II palette values as the redesign target. Night SHALL use ink/slate surfaces and bright neutral text; Daylight SHALL use pale chrome and nearly white listings. Both SHALL retain blue selection and distinct brass cursor roles. Explicit and system-mode light declarations SHALL remain identical. Body text SHALL meet 4.5:1; large text and non-text state indicators SHALL meet 3:1. Inactive cursor outlines SHALL meet 3:1 in night-helm and light; existing base-dark exemptions MUST NOT be broadened. Stored IDs, theme-cycle order and defaults SHALL remain unchanged.

#### Scenario: Contrast verified
- **WHEN** the refreshed palette is finalized
- **THEN** every used text/state role pair meets its contrast floor, verified by computation and a screenshot of the running shell.

#### Scenario: Day watch parity
- **WHEN** explicit light and system-mode light blocks are compared
- **THEN** they declare identical properties and values; both render the approved Daylight roles.

#### Scenario: Inactive cursor outline gated
- **WHEN** the contrast gate runs
- **THEN** cursor-outline-inactive against surface-base is enforced at 3:1 in night-helm and light.

#### Scenario: Existing theme choice survives
- **WHEN** an existing settings file selects light, dark, system or night-helm
- **THEN** the same ID and selection remain valid after the redesign without changing the saved default.

### Requirement: Identity icon set — Phosphor regular
Inline chrome, provider, empty-state and generic fallback glyphs SHALL use licensed vendored Phosphor regular artwork and semantic role colors. File rows SHALL consume the system-themed artwork and bundled fallback permitted by the completed themed-file-icons change, including native color artwork that does not use currentColor. Components MUST NOT embed ad hoc paths or per-icon literal colors. Existing class names/hooks SHALL be retained where their contract remains unchanged.

#### Scenario: Rows render Phosphor entry glyphs
- **WHEN** themed artwork is pending or unavailable for a directory, file or symlink row
- **THEN** the row renders its appropriate bundled/generic glyph inside the configured clamped icon box without blocking listing.

#### Scenario: One set everywhere
- **WHEN** frontend inline chrome glyph sources are inspected
- **THEN** they resolve through the licensed vendored Phosphor module; file-type artwork enters through the bounded resolver/fallback catalog.

#### Scenario: Native color is retained
- **WHEN** the icon theme resolves a colored type icon
- **THEN** the pane displays that artwork without flattening it to monochrome currentColor.

### Requirement: Row density modes
Following the user-approved September 6, 2026 measurement correction, the frontend SHALL support compact 27px, default 33px and comfortable 39px rows selected by data-density (absent means default). Density SHALL repick only row geometry; icon size SHALL remain the independent ui.icon_size axis supplied by themed-file-icons, with small/medium/large 12/14/20px nominal icons clamped within the row. The virtualizer SHALL derive height from the token, remeasure on density changes and retain cursor visibility. Persisted density and icon size SHALL apply before first render.

#### Scenario: Density re-picks the row grid
- **WHEN** compact density is selected
- **THEN** rows and virtual window arithmetic use 27px while the independent icon-size choice remains unchanged.

#### Scenario: Runtime density change
- **WHEN** density changes while the shell is running
- **THEN** rows resize without restart and cursor visibility is retained.

#### Scenario: No duplicated row-height constant
- **WHEN** panel source is inspected
- **THEN** row height comes from the shared CSS token rather than a second JS literal.

#### Scenario: Large icons do not grow compact rows
- **WHEN** large icons are selected with compact density
- **THEN** icons clamp inside 27px rows without re-enumeration or column misalignment.
