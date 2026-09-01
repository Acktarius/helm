## MODIFIED Requirements

### Requirement: Connect by nickname mounts via existing SFTP path
`connections.connect` SHALL resolve a nickname to saved params. For `sftp` it
SHALL mount an SFTP Location using the same connect semantics as
`locations.connect` (including keychain password resolution). For `smb` it
SHALL run the Open sequence for the saved host/share (planner mount argv,
interactive wait bound, skip spawn when already listed, matching network
Location wins after a failed child, optional pane). Password MUST NOT be read
from the connections store. SMB connect MUST NOT send a password argument.

#### Scenario: Connect mounts remote Location
- **WHEN** a saved sftp connection exists and keychain (or test store) has the
  password
- **THEN** `connections.connect` with that nickname results in
  `locations.list` including a remote Location for that host/user

#### Scenario: SMB connect opens a matching network Location
- **WHEN** a saved smb connection exists and a matching network Location is
  listed after the Open sequence
- **THEN** `connections.connect` with that nickname results in that Location
  being listed as connected and, when a pane is supplied, opened in that pane

#### Scenario: Unknown nickname fails
- **WHEN** connect is requested for a nickname not in the store
- **THEN** a typed not-found error is returned and no mount is created

### Requirement: Auto-reconnect on workspace open
The workspace SHALL attempt to connect each saved entry with
`auto_reconnect = true` when a connections store is configured and
auto-reconnect is not disabled. SFTP attempts SHALL run before a configured
session snapshot restores its tabs. SMB attempts SHALL use the mount-argv
Open sequence with the short wait bound and without navigating a pane,
including skip-if-listed and Location-wins after a failed child. Failures
MUST NOT prevent the workspace from opening; successes MUST register
Locations as for an explicit connect, and failures MUST remain available to
the caller as a bounded, secret-free report.

#### Scenario: Flagged entries connect on open
- **WHEN** the store has one auto_reconnect entry with reachable fixture
  credentials and workspace opens with auto-reconnect enabled
- **THEN** `locations.list` includes that remote Location without an explicit
  connect command

#### Scenario: Flagged SMB remounts on open
- **WHEN** the store has one auto_reconnect SMB entry and a matching network
  Location can be listed after the mount argv
- **THEN** that nickname is recorded as connected in the auto-reconnect report
  without an explicit connect command

#### Scenario: Reconnect precedes session tab restore
- **WHEN** a session contains a tab below the mount root of a reachable flagged SFTP connection
- **THEN** workspace open reconnects that connection first and the tab opens its saved remote path through the SFTP provider

#### Scenario: Opt-out skips auto-reconnect
- **WHEN** workspace opens with auto-reconnect disabled
- **THEN** no saved connections are connected solely due to open

#### Scenario: Failed reconnect stays visible and non-fatal
- **WHEN** a flagged saved connection cannot authenticate or connect during workspace open
- **THEN** the workspace opens at its safe local root and the caller receives a failure naming the saved nickname and reason without any credential value
