## MODIFIED Requirements

### Requirement: Locations drive menu overlay

The desktop shell SHALL provide a locations overlay opened when `panel.drive_menu`
executes successfully. The desktop SHALL start the workspace continuous-discovery
lifecycle after its composite discovery probe is configured. The overlay MUST
render `Query::Locations` and saved connections without waiting for network
discovery, read the current cached discovery query, and append a last Discovered
section. While the overlay is open, each `LocationsChanged` invalidation SHALL
cause it to re-query that cache so late arrivals, changes, and removals appear
without closing the menu. Opening the menu MUST NOT start a synchronous discovery
command. Mounted rows SHALL keep kind-specific provider glyphs and honest capacity.
The Discovered header alone SHALL show discovery or partial-error state, and
successful candidates MUST remain visible beside partial errors.

An SFTP candidate SHALL open the existing connection form prefilled with
instance-derived nickname, host, and port while leaving username/password to the
user and saving nothing automatically. A correlated SMB candidate SHALL open its
mounted Location in the target pane. An unmounted SMB candidate and every
OS-mount advisory candidate SHALL remain informational with `Mount with OS` and
MUST NOT expose a false in-app mount action. An external-client advisory candidate
SHALL remain informational with `Use external client` and MUST run no command.
Device-info SHALL improve the matching row label and MUST NOT create its own row.
Filtering SHALL include candidate label, host, service identifier, and port while
keeping source-section order. Escape/cancel SHALL navigate nothing, and workspace
chords MUST NOT reach the workspace while the overlay owns focus.

#### Scenario: Alt+F1 opens locations for the left pane
- **WHEN** the user completes the chord bound to `panel.drive_menu` with `pane=left`
- **THEN** mounted and saved rows are visible and focused for the left pane without waiting for a discovery browse

#### Scenario: Late candidate appears in the open menu
- **WHEN** the Locations menu is open and continuous merged discovery publishes a changed snapshot containing new candidates
- **THEN** the menu re-queries discovered locations and renders those candidates without closing or reopening

#### Scenario: Disappeared candidate leaves the open menu
- **WHEN** a later changed snapshot no longer contains a candidate currently shown in the open menu
- **THEN** the menu re-queries and removes that candidate without changing mounted or saved rows

#### Scenario: Known capacity renders text and bar
- **WHEN** a location has known total and available bytes
- **THEN** its row shows the provider glyph, human-readable available/total text, and a bar filled by used divided by total

#### Scenario: Unknown capacity is not fabricated
- **WHEN** a Location has no capacity data
- **THEN** its row says space is unknown and renders no determinate used-space fill

#### Scenario: SFTP discovery prefills connection form
- **WHEN** the user confirms a discovered SFTP row
- **THEN** the Locations menu closes and the existing connection form opens with nickname, host, and port prefilled but no username, password, or silent save

#### Scenario: Correlated SMB opens mounted location
- **WHEN** a discovered SMB candidate carries a mounted Location id and the user confirms it
- **THEN** `locations.open` runs with that id and the overlay target pane

#### Scenario: OS-mount advisory is honest and inert
- **WHEN** the user confirms an unmounted SMB, AFP, NFS, or Publication Services computer row
- **THEN** its row says `Mount with OS` and performs no command

#### Scenario: External-client advisory is honest and inert
- **WHEN** the user confirms a WebDAV, secure WebDAV, or FTP row
- **THEN** its row says `Use external client` and performs no command

#### Scenario: Device info enriches without adding a row
- **WHEN** device-info metadata matches a supported service host
- **THEN** the supported service row uses the enriched label and the menu contains no standalone device-info row

#### Scenario: Partial discovery failure preserves useful rows
- **WHEN** either discovery backend returns candidates plus a browse error
- **THEN** mounted, saved, and successful discovered rows remain usable while only the Discovered section reports the error

#### Scenario: Escape dismisses without navigating
- **WHEN** the locations overlay is open and the user presses Escape
- **THEN** the overlay closes and no open, connect, mount, or external command runs

