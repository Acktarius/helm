## MODIFIED Requirements

### Requirement: A validated SMB URL opens with the OS default handler

The system-opener port SHALL support canonical SMB URLs and structured mount
argv in addition to local paths. Arbitrary caller-provided URLs MUST NOT reach
this port through the SMB assistance command; the command SHALL rebuild and
validate the URL from host and share fields first.

On Linux desktop, `invoke_wait` for SMB assistance SHALL mount via GIO
`mount_enclosing_volume` with GTK `MountOperation` and MUST NOT capture
`gio` CLI stdio (that swallows the OS login dialog). On CLI/TTY Linux,
`invoke_wait` SHALL spawn the planner argv (`gio mount` plus the URL) with
inherited stdio and wait until the child exits or five minutes. Failure
reasons SHALL be the GIO/GVfs or child text; they MUST NOT tell the user to
install `xdg-open` for this path. Local `file.open_system` MUST remain
detached. Test doubles SHALL record, refuse, or fail URLs and mount argv
without spawning.

#### Scenario: Linux desktop mount uses GTK MountOperation
- **WHEN** the desktop Open command mounts an SMB URL on Linux
- **THEN** the opener uses GIO mount with GTK MountOperation rather than a stdio-captured `gio` process

#### Scenario: CLI mount inherits a terminal
- **WHEN** `helm-cli smb-assist --open` runs on a TTY
- **THEN** `gio mount` is spawned with inherited stdio so the user can authenticate in that terminal

#### Scenario: Early GVfs failure stays typed without an xdg-open hint
- **WHEN** the mount fails and no matching network Location is listed
- **THEN** the command returns a typed URL-open error containing the GVfs/GIO or child reason and does not mention `xdg-open`

#### Scenario: Local file open stays detached
- **WHEN** `file.open_system` is dispatched for a local path
- **THEN** the command reports spawn success without waiting for the child or capturing SMB wait behavior
