## MODIFIED Requirements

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
