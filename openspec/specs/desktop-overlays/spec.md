# desktop-overlays Specification

## Purpose

Desktop discoverability chrome: command palette, hotlist picker, and history
list overlays over core queries/commands (no second source of truth).
## Requirements
### Requirement: Command palette overlay

The desktop shell SHALL provide a command palette overlay opened when
`palette.open` executes successfully. The overlay MUST list commands from
`Query::Commands` (including current bindings), support fuzzy filtering by
title/id, execute the selected command through the normal execute path, and
dismiss on Escape or explicit cancel without executing. Workspace chords
MUST NOT reach the workspace while the palette owns focus.

#### Scenario: Ctrl+P opens the palette

- **WHEN** the user completes the chord bound to `palette.open`
- **THEN** the palette overlay is visible and focused

#### Scenario: Selecting a command executes it

- **WHEN** the user confirms a command in the palette
- **THEN** that command is executed through the shell's normal execute path
  and the palette dismisses

#### Scenario: Escape dismisses without executing

- **WHEN** the palette is open and the user presses Escape
- **THEN** the palette closes and no palette-initiated execute runs

### Requirement: Hotlist picker overlay

The desktop shell SHALL provide a hotlist overlay that lists persisted entries from `Query::Hotlist`, allows navigating to a chosen entry via `hotlist.go`, and offers adding the active tab's path via `hotlist.add`. When `hotlist.go` requires a name argument (including after `Ctrl+D`), the shell MUST open this picker instead of the generic name prompt. Workspace chords MUST NOT reach the workspace while the hotlist overlay owns focus. An entry added successfully MUST remain present after the native desktop process is stopped and restarted against the same hotlist store.

#### Scenario: Ctrl+D opens the hotlist picker

- **WHEN** the user completes the chord bound to `hotlist.go` without a name
- **THEN** the hotlist overlay is visible (not the generic name prompt)

#### Scenario: Add current then go

- **WHEN** the user adds the current directory from the hotlist overlay and then selects that entry
- **THEN** the active tab navigates to that path via `hotlist.go`

#### Scenario: Added entry survives desktop restart

- **WHEN** the user adds the current directory, stops the desktop, restarts it with the same hotlist store, and opens the picker
- **THEN** the entry is still listed with the same name and path and selecting it navigates the active pane there

### Requirement: History list overlay

The desktop shell SHALL provide a history overlay opened when
`nav.history_list` executes successfully. The overlay MUST show the active
tab's back and forward directory stacks from the history query, let the user
navigate to a chosen path, and dismiss on Escape. Workspace chords MUST NOT
reach the workspace while the history overlay owns focus.

#### Scenario: Alt+Down opens history

- **WHEN** the user completes the chord bound to `nav.history_list`
- **THEN** the history overlay is visible with the active tab's stacks

#### Scenario: Picking a history entry navigates

- **WHEN** the user confirms a path in the history overlay
- **THEN** the active tab navigates to that path and the overlay dismisses

### Requirement: Locations drive menu overlay

The desktop shell SHALL provide a locations overlay opened when `panel.drive_menu`
executes successfully. The desktop SHALL start the workspace continuous-discovery
lifecycle after its composite discovery probe is configured. The overlay MUST
render `Query::Locations` and saved connections without waiting for network
discovery, read the current cached discovery query, and compose network server and share rows with discovery status. While the overlay is open, each `LocationsChanged` invalidation SHALL
cause it to re-query that cache so late arrivals, changes, and removals appear
without closing the menu. Opening the menu MUST NOT start a synchronous discovery
command. Mounted rows SHALL keep kind-specific provider glyphs and honest capacity.
The network discovery status area SHALL show discovery or partial-error state, and
successful candidates MUST remain visible beside partial errors. A visible **Connect to server** action SHALL open the unified manual SFTP/SMB dialog without
navigating either pane.

An SFTP candidate SHALL open the unified add-network-location dialog in SFTP mode,
prefilled with instance-derived nickname, host, and port while leaving username and
password empty and saving nothing automatically. An SMB server candidate SHALL open the server share browser regardless of mounted shares. Connected share shortcuts SHALL open their mounted Location in the target pane; manual share entry SHALL open the unified dialog with that host prefilled; AFP, NFS, and Publication
Services OS-mount advisories SHALL remain informational with `Mount with OS` and MUST
run no command. An external-client advisory candidate SHALL remain informational with
`Use external client` and MUST run no command. Device-info SHALL improve the matching
row label and MUST NOT create its own row. Filtering SHALL include candidate label,
host, service identifier, and port while retaining stable server/share grouping. Escape/cancel
SHALL navigate nothing, and workspace chords MUST NOT reach the workspace while the
overlay owns focus.

#### Scenario: Alt+F1 opens locations for the left pane
- **WHEN** the user completes the chord bound to `panel.drive_menu` with `pane=left`
- **THEN** mounted and saved rows are visible and focused for the left pane without waiting for a discovery browse

#### Scenario: Manual add is visible
- **WHEN** the user opens either pane's Locations menu and activates **Connect to server**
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

#### Scenario: Server and mounted share have separate actions
- **WHEN** an SMB server has a mounted share
- **THEN** its server row opens the share browser and the connected share shortcut opens that share in the overlay target pane

#### Scenario: Unmounted SMB opens share browser
- **WHEN** the user confirms an unmounted discovered SMB server row
- **THEN** its share browser opens with a manual-entry action that prefills setup for that host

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
- **THEN** mounted, saved, and successful discovered rows remain usable while the discovery status area reports the error

#### Scenario: Escape dismisses without navigating
- **WHEN** the locations overlay is open and the user presses Escape
- **THEN** the overlay closes and no open, connect, mount, or external command runs

### Requirement: Config UI overlay

The desktop shell SHALL carry a Config UI overlay alongside the palette, hotlist, history and
locations overlays, honouring the same contract they do: a native modal dialog, dismissal through
the shared close path, and chord suppression while it owns focus.

Chord suppression is named in one shared helper rather than an early return per overlay,
specifically so a missing entry is visible without a DOM. The Config UI SHALL be listed there like
every other overlay.

#### Scenario: The overlay is dismissable by the shared path

- **WHEN** the Config UI overlay is dismissed
- **THEN** it closes through the same dismissal path the other shell overlays use

#### Scenario: Chord suppression names the Config UI

- **WHEN** the shared chord-suppression state reports whether workspace chords must be withheld
- **THEN** an open Config UI is one of the states that withholds them

#### Scenario: Chord capture is not chord resolution

- **WHEN** the Config UI is capturing a chord for a rebind
- **THEN** the captured key event is transcribed without being fed to the chord resolver, so no
  pending-prefix state is created and no command executes

### Requirement: Unmounted discovered SMB opens assisted-mount dialog

The desktop Locations menu SHALL open the unified add-network-location dialog in SMB
mode when the user activates an unmounted discovered SMB candidate. The dialog SHALL
prefill the host, require an explicit share name, auto-query the assistance plan when
host and share are valid, and offer **Copy command** and **Open**. It MUST remain
keyboard-complete, keep errors visible without closing, and MUST NOT contain
credential inputs. **Open** SHALL run `locations.open_smb_assist` with the overlay
target pane. On a matching network Location the dialog SHALL close after the pane
navigates. On opener or missing-Location errors the dialog SHALL stay open and show
the typed reason. It MUST NOT claim the system file manager opened. Correlated SMB
rows SHALL retain immediate Location open; all other advisory kinds SHALL retain
their current inert behavior.

#### Scenario: Unmounted SMB requests an explicit share
- **WHEN** the user confirms an unmounted discovered SMB row
- **THEN** the Locations menu closes and the unified dialog selects SMB with the discovered host prefilled and an empty share field

#### Scenario: Copy uses core-owned command text
- **WHEN** a valid plan is visible and the user chooses **Copy command**
- **THEN** the exact returned command is written to the clipboard, success is announced, and no open or mount command runs

#### Scenario: Open navigates the pane on success
- **WHEN** host and share are valid and the user chooses **Open** and a matching network Location is listed
- **THEN** `locations.open_smb_assist` runs with that host, share, and the overlay pane, and the dialog closes after the pane shows that Location

#### Scenario: Open failure stays in the dialog
- **WHEN** Open hits an opener error or the share does not appear as a Location
- **THEN** the dialog remains open, presents the concrete error, and does not show a success line that the system file manager opened

#### Scenario: Clipboard or opener failure stays actionable
- **WHEN** copying is denied or the system opener refuses to start
- **THEN** the dialog remains open and presents the concrete error without losing host/share input

#### Scenario: Non-SMB advisory behavior is unchanged
- **WHEN** the user activates an AFP, NFS, Publication Services, WebDAV, secure WebDAV, or FTP row
- **THEN** the row remains informational and runs no assisted SMB command

### Requirement: Unified manual network-location dialog

The desktop SHALL provide one **Connect to server** dialog with an explicit SFTP or SMB selector. Both protocols SHALL offer Connect and open into the invoking pane and an explicit Save only action. Save this location SHALL default off and control persistence independently of a generated editable name; startup connection SHALL require saving. SFTP SHALL preserve keychain/password and typed host-key verification. SMB SHALL keep credentials OS-owned and offer share browsing/manual entry. Required visible fields SHALL be validated before dispatch. Switching type SHALL dispatch nothing and preserve protocol drafts. Port and Starting folder SHALL be available under Advanced; OS command details SHALL be secondary.

The dialog SHALL automatically parse explicit pasted `sftp://`, `smb://`, and UNC input into the visible
fields and select the matching type. Parsed values MUST remain editable. Input with an
unsupported scheme, missing host, invalid port, invalid encoding, extra SMB path
segments, or a URL password SHALL show an inline error and MUST dispatch nothing.

#### Scenario: Manual SFTP save uses existing persistence
- **WHEN** the user fills all required SFTP fields and chooses **Save only**
- **THEN** `connections.save` receives the visible secret-free fields and the saved connection becomes available through `Query::Connections`

#### Scenario: Manual SMB Open uses core Open sequence
- **WHEN** the user fills host and share in SMB mode and chooses **Connect and open**
- **THEN** `locations.open_smb_assist` receives that host/share and the invoking pane, with no Preview action required

#### Scenario: Explicitly saved SMB connection
- **WHEN** the user selects Save this location and fills a valid SMB endpoint and name
- **THEN** the action persists the non-secret SMB fields, with startup preference only when selected; an unsaved Connect and open creates no shortcut

#### Scenario: SFTP URL fills visible fields
- **WHEN** the user applies `sftp://alice@files.example:2222/srv/data`
- **THEN** SFTP is selected and username, host, port, and remote root are visibly editable before any save

#### Scenario: SMB and UNC input fill visible fields
- **WHEN** the user applies `smb://nas.local/Team%20Files` or `\\nas.local\Team Files`
- **THEN** SMB is selected and host/share are visibly editable before any open

#### Scenario: Secret-bearing URL is refused
- **WHEN** the user applies a URL containing a password
- **THEN** the dialog reports that passwords are not accepted in addresses and saves or opens nothing

#### Scenario: Type selector is keyboard complete
- **WHEN** focus is inside the dialog and the user operates its native controls with the keyboard
- **THEN** type selection, field entry, validation, primary actions, and close are reachable without workspace chords executing

