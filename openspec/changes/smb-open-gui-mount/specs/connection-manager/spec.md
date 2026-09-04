## MODIFIED Requirements

### Requirement: Connect by nickname mounts via existing SFTP path
`connections.connect` SHALL resolve a nickname to saved params. For `sftp` it
SHALL mount an SFTP Location using the same connect semantics as
`locations.connect` (including keychain password resolution). For `smb` it
SHALL run the Open sequence for the saved host/share. On Linux desktop that
sequence SHALL use the GUI GIO/GTK mount opener. Password MUST NOT be read
from the connections store. SMB connect MUST NOT send a password argument.

#### Scenario: SMB connect opens a matching network Location
- **WHEN** a saved smb connection exists and a matching network Location is
  listed after the Open sequence
- **THEN** `connections.connect` with that nickname results in that Location
  being listed as connected and, when a pane is supplied, opened in that pane

### Requirement: Auto-reconnect on workspace open
The workspace SHALL attempt to connect each saved entry with
`auto_reconnect = true` when a connections store is configured and
auto-reconnect is not disabled. SMB attempts SHALL use the short wait bound
without a credential dialog and without navigating a pane. Failures MUST NOT
prevent the workspace from opening; failures MUST remain secret-free.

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
