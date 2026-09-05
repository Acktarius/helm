## MODIFIED Requirements

### Requirement: Assisted SMB mount is documented as OS-owned
User and operator docs SHALL describe Linux desktop Connect and open as showing the OS
(GVfs/GTK) login dialog, not as success of a system file manager, and SHALL
NOT tell desktop users to run `gio mount` in a terminal to authenticate.
CLI `--open` MAY still be documented as a terminal prompt. Helm MUST NOT be
described as storing an SMB password.

#### Scenario: User guide names the OS login dialog
- **WHEN** a reader opens the network-locations section of the user guide
- **THEN** Connect and open on Linux desktop is described as the OS credential dialog
  (not a terminal `gio mount` step)

#### Scenario: Guide says an already-mounted share just opens
- **WHEN** a reader opens the NAS / SMB section of the user guide
- **THEN** it says Open goes to an already-mounted share and does not treat
  “already mounted” as an error

#### Scenario: Guide names the visible connection actions
- **WHEN** an operator reads the Connect to server section
- **THEN** it documents Connect and open as OS mount/auth, explicit saved SMB rows, share browsing/disconnect, and connect-at-startup without claiming Helm mounted the share itself
