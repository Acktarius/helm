## MODIFIED Requirements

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

The desktop SHALL provide one **Add network location** dialog with an explicit SFTP
or SMB type selector. SFTP SHALL show nickname, host, port, username, remote root,
and auto-reconnect and SHALL save through the existing secret-free connection flow.
SMB SHALL show nickname, host, share, and connect-at-startup. A non-empty SMB
nickname SHALL save `kind=smb` through `connections.save` before Open. Open SHALL
not require a Preview click. Only fields for the selected type SHALL be shown,
required visible fields SHALL be validated before dispatch, and switching type SHALL
dispatch nothing.

The dialog SHALL optionally parse `sftp://`, `smb://`, and UNC input into the visible
fields and select the matching type. Parsed values MUST remain editable. Input with an
unsupported scheme, missing host, invalid port, invalid encoding, extra SMB path
segments, or a URL password SHALL show an inline error and MUST dispatch nothing.

#### Scenario: Manual SFTP save uses existing persistence
- **WHEN** the user fills all required SFTP fields and chooses **Save SFTP connection**
- **THEN** `connections.save` receives the visible secret-free fields and the saved connection becomes available through `Query::Connections`

#### Scenario: Manual SMB Open uses core Open sequence
- **WHEN** the user fills host and share in SMB mode and chooses **Open**
- **THEN** `locations.open_smb_assist` receives that host/share and the invoking pane, with no Preview action required

#### Scenario: Named SMB Open saves a connection
- **WHEN** the user fills nickname, host, share, and connect-at-startup and chooses **Open**
- **THEN** `connections.save` persists `kind=smb` with those non-secret fields before the Open sequence runs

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
