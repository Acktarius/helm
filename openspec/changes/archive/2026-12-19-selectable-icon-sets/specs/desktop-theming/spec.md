## MODIFIED Requirements

### Requirement: Identity icon set — Phosphor regular
Desktop Settings SHALL offer independent file and toolbar choices of Outline (default), Prism, Solid and System. System toolbar artwork and secondary interface glyphs SHALL use licensed Phosphor regular. Artwork SHALL use shared components and theme-aware colors. The user SHALL be able to preview, apply and reset preferences including folder color and native application icons. Core SHALL validate and persist preferences and expose them through CLI JSON and dry runs.

#### Scenario: Existing profile
- **WHEN** no icon preferences are present
- **THEN** both choices are Outline and native application icons are enabled

#### Scenario: Independent choices
- **WHEN** a user previews Prism files with Solid toolbar buttons and saves
- **THEN** both selections survive reopening while density and icon size stay unchanged

#### Scenario: Importing file artwork
- **WHEN** a user selects a JSON pack of supported roles and bounded SVG paths
- **THEN** the preview shows those paths with Outline for missing roles, and invalid or active content cannot be saved

#### Scenario: Rows render Phosphor entry glyphs
- **WHEN** System artwork is pending or unavailable for a directory, file or symlink row
- **THEN** the row renders its appropriate bundled/generic glyph inside the configured clamped icon box without blocking listing.

#### Scenario: One set everywhere
- **WHEN** frontend inline chrome glyph sources are inspected
- **THEN** they resolve through the shared toolbar renderer or licensed vendored Phosphor module, with ordinary System file artwork supplied by the bounded resolver and fallback catalog.

#### Scenario: Native color is retained
- **WHEN** the System icon theme resolves a colored type icon
- **THEN** the pane displays that artwork without flattening it to monochrome currentColor.
