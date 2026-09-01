# desktop-connections Specification

## Purpose
TBD - created by archiving change phase-7-iii-deferred-chrome. Update Purpose after archive.
## Requirements
### Requirement: A palette-reachable connection manager lists saved connections
A registered ui-category command SHALL open the connection manager overlay from the
command palette (no default chord). The overlay SHALL list saved connections with
nickname, kind, host, and kind-specific fields (SFTP: port, username, remote root;
SMB: share), plus a connected indicator. SFTP rows SHALL show a credential-on-file
badge sourced from the wire query. SMB rows SHALL NOT show a Helm credential badge.
A malformed connections store SHALL surface through the shell's diagnostics pattern,
never as a silently empty list.

#### Scenario: Manager opens from the palette
- **WHEN** the user runs the connection-manager command from the palette
- **THEN** the overlay opens listing saved connections with connected and, for SFTP, credential badges

#### Scenario: SMB row lists without a credential badge
- **WHEN** a saved SMB connection is in the list
- **THEN** the row shows nickname, smb kind, host, and share and no Helm password badge

#### Scenario: Malformed store is diagnosed
- **WHEN** the connections file is malformed on disk
- **THEN** the overlay and status surface report the load failure reason instead of showing an empty list

### Requirement: Save, edit, and delete go through core commands
The overlay SHALL provide a form for creating or editing a saved connection dispatching
`connections.save`, and a delete action with confirmation dispatching
`connections.delete`. The form SHALL contain no persisted password field — saved
connections remain secret-free. After every mutation the list SHALL refresh from a
fresh query.

#### Scenario: Save then list round-trip
- **WHEN** the user saves a new connection from the form
- **THEN** `connections.save` is dispatched and the refreshed list shows the connection with its fields

### Requirement: Connect flows distinguish keychain and first-time credentials
Connecting a saved SFTP connection with a credential on file SHALL dispatch
`connections.connect` (keychain-resolved, no password in the payload). When no
credential is on file, the overlay SHALL prompt for a password and route the connect
through the parameterized connect command with store-password enabled, so the secret
goes to the keychain and never to the connections store. Connecting a saved SMB
connection SHALL dispatch `connections.connect` with no password prompt. A successful
connect SHALL be confirmed by a fresh query showing the connection as connected.

#### Scenario: Keychain connect
- **WHEN** the user connects a saved connection whose credential badge shows on-file
- **THEN** the keychain-based connect command is dispatched with no password in its arguments and the list refreshes to show it connected

#### Scenario: First-time connect stores to keychain
- **WHEN** the user connects a saved connection with no credential on file and enters a password
- **THEN** the parameterized connect is dispatched with store-password enabled, the password appears nowhere in persisted configuration, and the credential badge shows on-file afterward

#### Scenario: SMB connect has no password prompt
- **WHEN** the user connects a saved SMB connection
- **THEN** `connections.connect` is dispatched with no password argument or password prompt

### Requirement: Host-key trust is a structural prompt
An untrusted (first-seen) host key SHALL open a TOFU prompt showing the host and port,
offering accept-and-retry (re-dispatch with accept-new-host-key) or abort. A host-key
mismatch SHALL render as a refusal explaining that the key changed, with no accept
affordance. Both behaviors SHALL key off the typed error kinds, not error-message text.

#### Scenario: TOFU accept retries the connect
- **WHEN** a connect fails with the untrusted-host-key error
- **THEN** the prompt shows host and port, and accepting re-dispatches the connect with accept-new-host-key so it proceeds

#### Scenario: Mismatch cannot be accepted in the dialog
- **WHEN** a connect fails with the host-key-mismatch error
- **THEN** the overlay shows a refusal describing the change and offers no accept action

### Requirement: Disconnect is available for connected locations
The overlay SHALL offer disconnect for currently connected remote locations,
dispatching the existing disconnect command and refreshing status from a fresh query.

#### Scenario: Disconnect round-trip
- **WHEN** the user disconnects a connected entry
- **THEN** the disconnect command is dispatched and the refreshed list shows it disconnected

