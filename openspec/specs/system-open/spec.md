# system-open Specification

## Purpose
TBD - created by archiving change quick-view-focus-and-rich-preview. Update Purpose after archive.
## Requirements
### Requirement: A local file opens with the OS default handler

The command `file.open_system` SHALL open its target path with the
operating system's default handler (the `xdg-open` family: `xdg-open` on
Linux, `open` on macOS, `cmd /C start` on Windows) as a detached process
that outlives the workspace, resolving the target from the active cursor
when no explicit path is given. The spawn MUST NOT block the workspace and
MUST NOT capture the child's lifetime.

#### Scenario: Cursor file opens detached

- **WHEN** `file.open_system` is dispatched with the cursor on a local file
- **THEN** the platform opener is spawned detached for that path and the
  command reports success without waiting for the child

#### Scenario: Paths with spaces survive quoting

- **WHEN** `file.open_system` targets a local path containing spaces
- **THEN** the spawned opener receives the exact path as one argument

### Requirement: Non-local and failing targets refuse with typed errors

`file.open_system` SHALL fail with a typed error — and spawn nothing — when
the target is not on a local OS path (e.g. an SFTP location), and SHALL
surface a typed spawn error when the platform opener cannot be started.
The refusal MUST name the reason so frontends can present it honestly.

#### Scenario: Remote path refuses

- **WHEN** `file.open_system` targets a file on a remote provider
- **THEN** the command fails with a typed non-local-path error and no
  process is spawned

#### Scenario: Missing opener surfaces a typed error

- **WHEN** the platform opener binary cannot be spawned
- **THEN** the command fails with a typed spawn error rather than silent
  success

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

#### Scenario: SMB mount argv opens as structured arguments
- **WHEN** the SMB assistance command opens a valid plan and the mount process starts without an error
- **THEN** the platform receives the planner argv as separate arguments, including the whole URL as one argument

#### Scenario: Early GVfs failure stays typed without an xdg-open hint
- **WHEN** the mount fails and no matching network Location is listed
- **THEN** the command returns a typed URL-open error containing the GVfs/GIO or child reason and does not mention `xdg-open`

#### Scenario: URL opener refusal stays typed
- **WHEN** the mount process cannot start or a fake refuses the URL
- **THEN** the command returns a typed URL-open error and does not report a mounted share

#### Scenario: Local file open stays detached
- **WHEN** `file.open_system` is dispatched for a local path
- **THEN** the command reports spawn success without waiting for the child or capturing SMB wait behavior

