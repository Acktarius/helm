## MODIFIED Requirements

### Requirement: Identity icon set — Phosphor regular
Desktop Settings SHALL offer independent file and toolbar choices of Outline, Linea, Offset, Prism, Solid and System. New profiles SHALL start with System files on Windows and Outline files elsewhere, with an Outline toolbar on every platform. System toolbar artwork and secondary interface glyphs SHALL use licensed Phosphor regular. Artwork SHALL use shared components and theme-aware colors. The user SHALL be able to preview, apply and reset preferences including folder color and native application icons. Core SHALL validate and persist preferences and expose them through CLI JSON and dry runs.

#### Scenario: Existing profile
- **WHEN** a settings file exists without icon preferences
- **THEN** both choices are Outline and native application icons are enabled

#### Scenario: Independent choices
- **WHEN** a user previews Prism files with Solid toolbar buttons and saves
- **THEN** both selections survive reopening while density and icon size stay unchanged

#### Scenario: Built-in Linea and Offset artwork
- **WHEN** a user selects Linea or Offset for files or the toolbar
- **THEN** the selected artwork is available without an import, any saved pack is preserved, and both file sets show PDF lettering in rows and tiles

#### Scenario: Importing file artwork
- **WHEN** a user selects a JSON pack of supported roles and bounded SVG paths
- **THEN** the preview shows those paths with Outline for missing roles, and invalid or active content cannot be saved

#### Scenario: Rows render Phosphor entry glyphs
- **WHEN** System artwork is pending or unavailable for a directory or file row
- **THEN** the row renders that entry's Outline artwork, and a symlink row its Phosphor link glyph, inside the configured clamped icon box without blocking listing

#### Scenario: One set everywhere
- **WHEN** frontend inline chrome glyph sources are inspected
- **THEN** they resolve through the shared toolbar renderer or licensed vendored Phosphor module, with ordinary System file artwork supplied by the bounded resolver and fallback catalog.

#### Scenario: Native color is retained
- **WHEN** the System icon theme resolves a colored type icon
- **THEN** the pane displays that artwork without flattening it to monochrome currentColor.
