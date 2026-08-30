## MODIFIED Requirements

### Requirement: Locations drive menu overlay

The desktop shell SHALL provide a locations overlay opened when `panel.drive_menu`
executes successfully. The overlay MUST render `Query::Locations` and saved connections
without waiting for network discovery, then execute `locations.discover`, read the
cached discovery query, and append a last Discovered section. Mounted rows SHALL keep
kind-specific provider glyphs and honest capacity. The Discovered header alone SHALL
show browsing or partial-error state, and successful candidates MUST remain visible
beside partial errors.

An SFTP candidate SHALL open the existing connection form prefilled with instance-derived
nickname, host, and port while leaving username/password to the user and saving nothing
automatically. A correlated SMB candidate SHALL open its mounted Location in the target
pane. An unmounted SMB candidate SHALL remain informational with `Mount with OS` and MUST
NOT expose a false in-app mount action. Filtering SHALL include candidate label, host,
service type, and port while keeping source-section order. Escape/cancel SHALL navigate
nothing, and workspace chords MUST NOT reach the workspace while the overlay owns focus.

#### Scenario: Alt+F1 opens locations for the left pane
- **WHEN** the user completes the chord bound to `panel.drive_menu` with `pane=left`
- **THEN** mounted and saved rows are visible and focused for the left pane before discovery completes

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

#### Scenario: Unmounted SMB is honest
- **WHEN** a discovered SMB candidate has no correlated Location id
- **THEN** its row says `Mount with OS` and confirming it performs no command

#### Scenario: Partial discovery failure preserves useful rows
- **WHEN** discovery returns candidates plus a browse error
- **THEN** mounted, saved, and successful discovered rows remain usable while only the Discovered section reports the error

#### Scenario: Escape dismisses without navigating
- **WHEN** the locations overlay is open and the user presses Escape
- **THEN** the overlay closes and no open, connect, or mount command runs
