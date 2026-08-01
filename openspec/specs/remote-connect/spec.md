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

