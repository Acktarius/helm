## MODIFIED Requirements

### Requirement: Auto-reconnect on workspace open
The workspace SHALL attempt to connect each saved entry with
`auto_reconnect = true` when a connections store is configured and
auto-reconnect is not disabled. Silent SFTP attempts SHALL run before publishing live listings for their matching remote session tabs, while local and catalogue tabs restore without waiting. Attempts requiring human credentials or trust SHALL stop in an actionable state without a startup modal. SMB attempts SHALL use the short wait bound
without a credential dialog and without navigating a pane, including
skip-if-listed and Location-wins after a failed child. Failures
MUST NOT prevent the workspace from opening; successes MUST register
Locations as for an explicit connect, and failures MUST remain available to
the caller as a bounded, secret-free report.

#### Scenario: Flagged entries connect on open
- **WHEN** the store has one auto_reconnect entry with reachable fixture
  credentials and workspace opens with auto-reconnect enabled
- **THEN** `locations.list` includes that remote Location without an explicit
  connect command

#### Scenario: Flagged SMB remounts on open without a login window
- **WHEN** the store has one auto_reconnect SMB entry and workspace opens
- **THEN** Helm does not show a GTK/GVfs login dialog for that remount; a
  matching Location listed after the short wait is recorded as connected

#### Scenario: Already-mounted SMB remount is not a reconnect failure
- **WHEN** auto-reconnect invokes the silent mount argv and GVfs reports the
  location is already mounted
- **THEN** that nickname is recorded as connected when a matching network
  Location is listed, including a Linux GVfs `smb-share:` path, and MUST NOT
  appear as a reconnect failure

#### Scenario: Flagged SMB remounts on open
- **WHEN** the store has one auto_reconnect SMB entry and a matching network
  Location can be listed after the mount argv
- **THEN** that nickname is recorded as connected in the auto-reconnect report
  without an explicit connect command

#### Scenario: Reconnect precedes session tab restore
- **WHEN** a session contains a tab below the mount root of a reachable flagged SFTP connection
- **THEN** local tabs become usable independently, the connection reconnects before its live remote listing is published, and that tab opens its saved remote path through the SFTP provider

#### Scenario: Opt-out skips auto-reconnect
- **WHEN** workspace opens with auto-reconnect disabled
- **THEN** no saved connections are connected solely due to open

#### Scenario: Failed reconnect stays visible and non-fatal
- **WHEN** a flagged saved connection cannot authenticate or connect during workspace open
- **THEN** local tabs remain usable, affected known remote tabs retain Unavailable routes, and the caller receives a bounded report naming the saved nickname and reason without any credential value
