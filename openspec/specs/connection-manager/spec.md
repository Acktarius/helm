# connection-manager Specification

## Purpose
Saved remote connections (nickname + non-secret connect params) persisted as TOML under the platform data dir; CLI/core list/save/delete/connect-by-nickname and optional auto-reconnect on workspace open; secrets stay in the OS keychain.
## Requirements
### Requirement: Saved connections persist non-secret fields
Helm SHALL persist saved remote connections as structured TOML containing at
least nickname, kind, host, port, username, optional remote_root, and optional
auto_reconnect. The store MUST NOT contain passwords or other secrets.
Default path SHALL be under the platform data directory
(`connections.toml`); loaders MUST accept an injectable path for tests.

#### Scenario: Round-trip save and list
- **WHEN** a connection is saved with nickname, sftp kind, host, port, username,
  and auto_reconnect
- **THEN** a subsequent list returns the same non-secret fields and the on-disk
  TOML contains no password field

#### Scenario: Missing store is empty
- **WHEN** the connections file is absent
- **THEN** list returns an empty set and no error

#### Scenario: Malformed store fails loud
- **WHEN** the connections file is not valid TOML for the schema
- **THEN** load returns a typed error and does not silently ignore the file

### Requirement: Nickname uniquely identifies a saved connection
Nicknames SHALL be unique within the store. Save with an existing nickname
SHALL replace that entry (upsert). Delete by unknown nickname SHALL return a
typed not-found error. MVP kind MUST be `sftp`; unknown kinds MUST fail at load
or save.

#### Scenario: Upsert by nickname
- **WHEN** save is called twice with the same nickname and different host
- **THEN** list shows a single entry with the latest host

#### Scenario: Delete removes entry
- **WHEN** delete runs for an existing nickname
- **THEN** list no longer includes that nickname

#### Scenario: Unknown kind rejected
- **WHEN** a store entry or save request uses a kind other than `sftp`
- **THEN** the operation fails with a typed error

### Requirement: Connect by nickname mounts via existing SFTP path
`connections.connect` SHALL resolve a nickname to saved params and mount an
SFTP Location using the same connect semantics as `locations.connect`
(including keychain password resolution). Password MUST NOT be read from the
connections store.

#### Scenario: Connect mounts remote Location
- **WHEN** a saved sftp connection exists and keychain (or test store) has the
  password
- **THEN** `connections.connect` with that nickname results in
  `locations.list` including a remote Location for that host/user

#### Scenario: Unknown nickname fails
- **WHEN** connect is requested for a nickname not in the store
- **THEN** a typed not-found error is returned and no mount is created

### Requirement: Auto-reconnect on workspace open
The workspace SHALL attempt to connect each saved entry with
`auto_reconnect = true` when a connections store is configured and
auto-reconnect is not disabled. The attempt MUST run before a configured session
snapshot restores its tabs, so a successful connection registers the remote Location
before the saved remote path is opened. Failures MUST NOT prevent the workspace from
opening; successes MUST register remote Locations as for an explicit connect, and
failures MUST remain available to the caller as a bounded, secret-free report.

#### Scenario: Flagged entries connect on open
- **WHEN** the store has one auto_reconnect entry with reachable fixture
  credentials and workspace opens with auto-reconnect enabled
- **THEN** `locations.list` includes that remote Location without an explicit
  connect command

#### Scenario: Reconnect precedes session tab restore
- **WHEN** a session contains a tab below the mount root of a reachable flagged SFTP connection
- **THEN** workspace open reconnects that connection first and the tab opens its saved remote path through the SFTP provider

#### Scenario: Opt-out skips auto-reconnect
- **WHEN** workspace opens with auto-reconnect disabled
- **THEN** no saved connections are connected solely due to open

#### Scenario: Failed reconnect stays visible and non-fatal
- **WHEN** a flagged saved connection cannot authenticate or connect during workspace open
- **THEN** the workspace opens at its safe local root and the caller receives a failure naming the saved nickname and reason without any credential value

### Requirement: Headless CLI manages saved connections
`helm-cli` SHALL expose list, save, delete, and connect-by-nickname for the
connections store, and MUST prove the product loop against a fixture SFTP
server without a public network host.

#### Scenario: CLI CRUD and connect e2e
- **WHEN** the e2e script saves a connection, lists it, connects by nickname
  against the fixture, and deletes it
- **THEN** list/connect/delete domain effects match and the script exits
  successfully
