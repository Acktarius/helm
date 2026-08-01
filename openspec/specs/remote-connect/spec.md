# remote-connect Specification

## Purpose
TBD - created by archiving change phase-5-sftp-provider. Update Purpose after archive.
## Requirements
### Requirement: Connect mounts an SFTP Location
Helm SHALL support connecting to an SFTP endpoint (host, port, user, auth material,
optional remote start path) such that a `Location` is registered and an `SftpProvider`
is mounted on the workspace `MountTable` at that Location’s root. Disconnect MUST
unmount and remove or mark the Location inactive without affecting other mounts.

#### Scenario: Connect then list locations
- **WHEN** a successful SFTP connect completes
- **THEN** `locations.list` includes a remote Location for that connection

#### Scenario: Open navigates to remote root
- **WHEN** `locations.open` runs with the connected remote Location id
- **THEN** the target pane path is the remote Location root and listing uses the SFTP provider

#### Scenario: Disconnect removes mount
- **WHEN** disconnect runs for that Location
- **THEN** subsequent resolve/open of that root fails or no longer uses the SFTP mount

### Requirement: Headless product loop without internet
CI and `helm-cli` MUST prove connect→open→list against a **fixture** SFTP server
(embedded or local test helper), not a public host.

#### Scenario: CLI e2e against fixture
- **WHEN** the e2e script starts a fixture SFTP server and runs connect + window query
- **THEN** remote fixture marker files appear in the pane listing and the run exits successfully

### Requirement: Shared connection handle with reconnect-with-backoff
Helm SHALL own a reusable SFTP connection handle (used by `SftpProvider`) that
performs reconnect-with-backoff and re-authentication when the underlying SSH
session is classified as disconnected. Ordinary remote status errors (not found,
permission, already exists) MUST NOT trigger reconnect. Exhausting the backoff
schedule MUST surface a typed I/O (or equivalent) failure to the caller.

#### Scenario: Reconnect after session drop
- **WHEN** the active SFTP session is dropped and a subsequent provider operation needs the session
- **THEN** the handle reconnects (within the backoff policy), re-authenticates with the same connect options, and the operation proceeds on the new session

#### Scenario: Non-disconnect errors do not reconnect
- **WHEN** a remote operation fails with a non-disconnect status (e.g. path not found)
- **THEN** the handle does not attempt reconnect and the typed error is returned

### Requirement: Fixture can disconnect active clients
The embedded SFTP fixture SHALL expose a way to disconnect currently connected
clients without shutting down the accept loop, so tests can force a reconnect
against the same fixture endpoint.

#### Scenario: Disconnect then accept again
- **WHEN** a test connects a provider, calls the fixture disconnect API, then performs another authenticated operation after reconnect
- **THEN** the second operation succeeds against the same fixture host/port

### Requirement: Mid-transfer product loop survives disconnect
Headless product loop MUST prove that a dual-pane `file.copy` involving SFTP
completes with matching bytes when the fixture disconnects mid-transfer and the
connection handle reconnects.

#### Scenario: CLI e2e mid-copy disconnect
- **WHEN** the e2e script starts the fixture, connects, starts a copy large enough to be in flight, disconnects fixture clients, and waits for job completion
- **THEN** the destination content matches the source and the run exits successfully

