## MODIFIED Requirements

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
