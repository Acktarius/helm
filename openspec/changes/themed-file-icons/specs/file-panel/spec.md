## MODIFIED Requirements

### Requirement: Deferred bounded file-type icons
File rows SHALL show an immediate generic icon and enrich it with the system icon theme's artwork for the file's type, falling back to Helm's bundled file-type artwork whenever the theme has no icon for that type or themed resolution is unavailable. Resolution SHALL use only names/kinds already present in bounded listing windows, coalesce duplicate types, bound cache and scheduled work, and ignore stale deliveries after navigation or disposal. Icons MUST NOT add file metadata/content reads, per-entry native probes, whole-directory frontend state, blocking listing dependencies, or row-height changes.

Falling back to bundled artwork SHALL be ordinary operation and MUST NOT be presented to the user as an error.

#### Scenario: Icons are slow or unavailable
- **WHEN** the icon catalog is delayed or fails to load
- **THEN** navigation, filtering and scrolling continue with generic icons and no unbounded retries

#### Scenario: Many files share one type
- **WHEN** a large directory contains repeated file extensions
- **THEN** resolution work is limited by the visible window's distinct types and the bounded cache, not directory size

#### Scenario: Listing refresh preserves resident artwork
- **WHEN** a refreshed listing generation still contains already-resolved types
- **THEN** their resident artwork remains published without an intermediate
  fallback that removes and recreates the visible images
- **AND** only types requested by the new bounded window remain in its artwork map

#### Scenario: Themed icons replace the bundled glyphs where available
- **WHEN** a pane lists files whose types the system icon theme can answer
- **THEN** those rows show the theme's icons, visibly distinguishing types from one another, while rows the theme cannot answer keep their bundled artwork in the same row geometry

#### Scenario: A row is never left without an icon
- **WHEN** themed resolution is unavailable, still pending, or returns no icon for a type
- **THEN** the row shows bundled or generic artwork instead, with no empty icon cell and no error surfaced

#### Scenario: Standard directories and extensionless files reach the icon service
- **WHEN** visible rows include ordinary directories, README, Makefile or dotfiles
- **THEN** directories share one standard folder-type request carrying the already
  loaded directory kind, and extensionless names remain distinct inputs to
  filename-only type inference
- **AND** no folder path variants or extra file probes are requested

#### Scenario: Symlinks retain their link symbol
- **WHEN** a visible row is a symbolic link, including a link to a directory
- **THEN** it keeps Helm's bundled link glyph without resolving target artwork

## ADDED Requirements

### Requirement: Icon size is configurable independently of row density
The pane SHALL size row icons from a configured icon-size choice that is independent of `ui.density`. Changing icon size MUST NOT change row height, disturb the fixed-height virtualized grid, or break header/cell alignment; the icon SHALL be clamped within the row box. The choice SHALL apply live, without restarting the application or re-reading the directory.

#### Scenario: Compact rows with large icons
- **WHEN** density is `compact` and the icon size is set to its largest choice
- **THEN** row height stays at the compact grid value, every column stays aligned, and the icons render at the larger size clamped within the row

#### Scenario: Changing icon size does not re-list
- **WHEN** the icon size is changed while a large directory is displayed
- **THEN** the visible rows re-render at the new size without a new directory enumeration and without losing cursor or selection
