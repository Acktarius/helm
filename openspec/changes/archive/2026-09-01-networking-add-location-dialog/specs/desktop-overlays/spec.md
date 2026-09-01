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
successful candidates MUST remain visible beside partial errors. A visible **Add
network location** action SHALL open the unified manual SFTP/SMB dialog without
navigating either pane.

An SFTP candidate SHALL open the unified add-network-location dialog in SFTP mode,
prefilled with instance-derived nickname, host, and port while leaving username and
password empty and saving nothing automatically. A correlated SMB candidate SHALL
open its mounted Location in the target pane. An unmounted SMB candidate SHALL open
the same unified dialog in SMB mode with its host prefilled; AFP, NFS, and Publication
Services OS-mount advisories SHALL remain informational with `Mount with OS` and MUST
run no command. An external-client advisory candidate SHALL remain informational with
`Use external client` and MUST run no command. Device-info SHALL improve the matching
row label and MUST NOT create its own row. Filtering SHALL include candidate label,
host, service identifier, and port while keeping source-section order. Escape/cancel
SHALL navigate nothing, and workspace chords MUST NOT reach the workspace while the
overlay owns focus.

#### Scenario: Alt+F1 opens locations for the left pane
- **WHEN** the user completes the chord bound to `panel.drive_menu` with `pane=left`
- **THEN** mounted and saved rows are visible and focused for the left pane without waiting for a discovery browse

#### Scenario: Manual add is visible
- **WHEN** the user opens either pane's Locations menu and activates **Add network location**
- **THEN** the menu closes and the unified dialog opens without navigating either pane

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

#### Scenario: SFTP discovery prefills unified dialog
- **WHEN** the user confirms a discovered SFTP row
- **THEN** the Locations menu closes and the unified dialog opens in SFTP mode with nickname, host, and port prefilled but no username, password, or silent save

#### Scenario: Correlated SMB opens mounted location
- **WHEN** a discovered SMB candidate carries a mounted Location id and the user confirms it
- **THEN** `locations.open` runs with that id and the overlay target pane

#### Scenario: Unmounted SMB prefills unified dialog
- **WHEN** the user confirms an unmounted discovered SMB row
- **THEN** the Locations menu closes and the unified dialog opens in SMB mode for that host

#### Scenario: Other OS-mount advisories stay honest and inert
- **WHEN** the user confirms an AFP, NFS, or Publication Services computer row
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

### Requirement: Unmounted discovered SMB opens assisted-mount dialog

The desktop Locations menu SHALL open the unified add-network-location dialog in SMB
mode when the user activates an unmounted discovered SMB candidate. The dialog SHALL
prefill the host, require an explicit share name, render the core-owned canonical URL
and platform command, and offer **Copy command** and **Open in system file manager**.
It MUST remain keyboard-complete, keep errors visible without closing, and MUST NOT
contain credential inputs or claim the share mounted. Correlated SMB rows SHALL retain
immediate Location open; all other advisory kinds SHALL retain their current inert
behavior.

#### Scenario: Unmounted SMB requests an explicit share
- **WHEN** the user confirms an unmounted discovered SMB row
- **THEN** the Locations menu closes and the unified dialog selects SMB with the discovered host prefilled and an empty share field

#### Scenario: Copy uses core-owned command text
- **WHEN** a valid plan is visible and the user chooses **Copy command**
- **THEN** the exact returned command is written to the clipboard, success is announced, and no open or mount command runs

#### Scenario: Open delegates to core and OS
- **WHEN** a valid plan is visible and the user chooses **Open in system file manager**
- **THEN** the registered core command opens the validated SMB URL and the dialog says only that the system file manager was opened

#### Scenario: Clipboard or opener failure stays actionable
- **WHEN** copying is denied or the system opener refuses to start
- **THEN** the dialog remains open and presents the concrete error without losing host/share input

#### Scenario: Non-SMB advisory behavior is unchanged
- **WHEN** the user activates an AFP, NFS, Publication Services, WebDAV, secure WebDAV, or FTP row
- **THEN** the row remains informational and runs no assisted SMB command

## ADDED Requirements

### Requirement: Unified manual network-location dialog

The desktop SHALL provide one **Add network location** dialog with an explicit SFTP
or SMB type selector. SFTP SHALL show nickname, host, port, username, remote root,
and auto-reconnect and SHALL save through the existing secret-free connection flow.
SMB SHALL show host and share and SHALL use the existing core-owned assistance flow.
Only fields for the selected type SHALL be shown, required visible fields SHALL be
validated before dispatch, and switching type SHALL dispatch nothing.

The dialog SHALL optionally parse `sftp://`, `smb://`, and UNC input into the visible
fields and select the matching type. Parsed values MUST remain editable. Input with an
unsupported scheme, missing host, invalid port, invalid encoding, extra SMB path
segments, or a URL password SHALL show an inline error and MUST dispatch nothing.

#### Scenario: Manual SFTP save uses existing persistence
- **WHEN** the user fills all required SFTP fields and chooses **Save SFTP connection**
- **THEN** `connections.save` receives the visible secret-free fields and the saved connection becomes available through `Query::Connections`

#### Scenario: Manual SMB preview uses core planner
- **WHEN** the user fills host and share in SMB mode and chooses **Preview**
- **THEN** `Query::SmbMountAssistance` receives only that host/share and the dialog renders its canonical URL and exact command

#### Scenario: SFTP URL fills visible fields
- **WHEN** the user applies `sftp://alice@files.example:2222/srv/data`
- **THEN** SFTP is selected and username, host, port, and remote root are visibly editable before any save

#### Scenario: SMB and UNC input fill visible fields
- **WHEN** the user applies `smb://nas.local/Team%20Files` or `\\nas.local\Team Files`
- **THEN** SMB is selected and host/share are visibly editable before any preview or open

#### Scenario: Secret-bearing URL is refused
- **WHEN** the user applies a URL containing a password
- **THEN** the dialog reports that passwords are not accepted in addresses and saves or opens nothing

#### Scenario: Type selector is keyboard complete
- **WHEN** focus is inside the dialog and the user operates its native controls with the keyboard
- **THEN** type selection, field entry, validation, primary actions, and close are reachable without workspace chords executing
