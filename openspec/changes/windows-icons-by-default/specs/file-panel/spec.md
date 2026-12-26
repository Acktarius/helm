## MODIFIED Requirements

### Requirement: Deferred bounded file-type icons
For the System set, the following native resolution requirements apply. For other sets Helm SHALL use scalable file and folder artwork in all layouts without requesting ordinary system type icons. Actual previews and link indicators keep precedence. The native application override SHALL be optional and restricted to eligible local entries. A folder color overrides the standard folder art.

With System selected, file rows SHALL show Helm's Outline artwork immediately and replace it with the system
icon theme's artwork for the file's type. They SHALL keep the Outline artwork
whenever the theme has no icon for that type (including when the platform
returns only a generic unassociated-file sheet) or themed resolution is
unavailable.

Panes SHALL request icons at the physical pixel size a row displays, from the
icon size setting and the current display scale, and SHALL request again when
either changes. An image drawn for another size MUST NOT be shown in its place.

For ordinary file types, resolution SHALL use only names and kinds already
present in bounded listing windows, coalesce duplicate types, bound cache and
scheduled work, and ignore stale deliveries after navigation or disposal.

For visible rows in a local directory listing whose entry matches the platform's
self-iconized allowlist (such as `.exe`, `.lnk`, `.ico`, `.cur`, `.ani`, and
`.scr` on Windows; `.app` and `.icns` on macOS; `.desktop` on Linux), the panel
MAY upgrade the row asynchronously from its per-type icon to its embedded
per-file icon. Per-file icon requests SHALL be restricted to the currently
visible bounded window, batched in small bounded chunks, validated on the
backend against the owning tab and listing generation (never trusting raw
arbitrary filesystem paths from the webview), cancelled and ignored when stale
after scrolling, navigation, or disposal, and governed by explicit retained-byte
and entry caps. Neither per-type nor per-file icons SHALL add blocking listing
dependencies, whole-directory frontend state, per-entry probing for
non-allowlisted types, or row-height changes.

Falling back to bundled or per-type artwork SHALL be ordinary operation and
MUST NOT be presented to the user as an error.

#### Scenario: Icons are slow or unavailable
- **WHEN** the icon catalog or per-file embedded icon resolution is delayed or
  fails to load
- **THEN** navigation, filtering and scrolling continue with generic or
  per-type icons and no unbounded retries

#### Scenario: Many files share one type
- **WHEN** a large directory contains repeated ordinary file extensions
- **THEN** per-type resolution work is limited by the visible window's distinct
  types and the bounded cache, not directory size, and no per-file extraction
  is scheduled for those entries

#### Scenario: Listing refresh preserves resident artwork
- **WHEN** a refreshed listing generation still contains already-resolved types
  or unchanged local allowlisted entries
- **THEN** their resident artwork remains published without an intermediate
  fallback that removes and recreates the visible images
- **AND** only keys requested by the new bounded window remain in its artwork
  map

#### Scenario: Themed icons replace the bundled glyphs where available
- **WHEN** a pane lists files whose types the system icon theme can answer
- **THEN** those rows show the theme's icons, visibly distinguishing types from
  one another, while rows the theme cannot answer (including unregistered
  Windows extensions) keep Helm's bundled artwork in the same row geometry

#### Scenario: Visible local executables upgrade to their embedded icons
- **WHEN** a pane displays a local directory containing visible allowlisted
  executables or shortcuts
- **THEN** each row renders immediately with its generic or per-type icon and
  upgrades asynchronously to its own embedded icon without changing row height
  or delaying directory reveal

#### Scenario: Non-local panes do not trigger per-file icon extraction
- **WHEN** a pane displays a remote location, archive, or virtual listing
  containing `.exe` or `.lnk` entries
- **THEN** those rows use only per-type or bundled artwork and never issue
  per-file embedded icon requests

#### Scenario: Navigation cancels stale per-file icon delivery
- **WHEN** a user navigates to another directory or scrolls away while a
  per-file embedded icon batch is in flight
- **THEN** the stale delivery is ignored and cannot paint icons onto the
  replacement rows

#### Scenario: A row is never left without an icon
- **WHEN** themed or embedded resolution is unavailable, still pending, or
  returns no icon
- **THEN** the row shows per-type, bundled, or generic artwork instead, with no
  empty icon cell and no error surfaced

#### Scenario: Standard directories and extensionless files reach the icon service
- **WHEN** visible rows include ordinary directories, README, Makefile or dotfiles
- **THEN** directories share one standard folder-type request carrying the already
  loaded directory kind, and extensionless names remain distinct inputs to
  filename-only type inference
- **AND** no folder path variants or extra file probes are requested

#### Scenario: Symlinks retain their link symbol
- **WHEN** a visible row is a symbolic link, including a link to a directory
- **THEN** it keeps Helm's bundled link glyph without resolving target artwork

#### Scenario: Unregistered developer and binary extensions show bundled category artwork
- **WHEN** a pane displays unregistered extensions such as `.json`, `.toml`,
  `.yaml`, `.bin`, `.pak`, `.dat`, or `.exe` without a themed/embedded icon
- **THEN** Helm displays recognizable bundled category artwork rather than an
  unthemed blank white page

#### Scenario: Large fallback artwork
- **WHEN** an image preview is unavailable in a tile
- **THEN** the selected pack supplies scalable artwork without enlarging a small system bitmap

#### Scenario: Display scale or icon size changes
- **WHEN** the display scale or the icon size setting changes while a request for the old size is still pending
- **THEN** the pane requests the visible types at the new size and ignores the late answer
