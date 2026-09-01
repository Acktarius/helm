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

The system-opener port SHALL support canonical SMB URLs in addition to local
paths. Production SHALL pass the URL as one argument to the platform default
handler without shell joining. For SMB assistance, production SHALL capture
stderr, wait up to a short bound (~2 seconds), and report a typed failure when
the child exits non-zero or prints an error. Local `file.open_system` MUST
remain detached and MUST NOT wait. Arbitrary caller-provided URLs MUST NOT
reach this port through the SMB assistance command; the command SHALL rebuild
and validate the URL from host and share fields first. Test doubles SHALL
record, refuse, or fail URLs with a configured reason without spawning.

#### Scenario: SMB URL opens as one argument
- **WHEN** the SMB assistance command opens a valid canonical URL and the opener starts without an error
- **THEN** the platform handler receives the whole URL as one argument

#### Scenario: Early opener or GVfs failure stays typed
- **WHEN** the URL opener exits non-zero or prints an error within the wait bound
- **THEN** the command returns a typed URL-open error containing that reason and does not report success

#### Scenario: URL opener refusal stays typed
- **WHEN** the opener cannot start or a fake refuses the URL
- **THEN** the command returns a typed URL-open error and does not report a mounted share

#### Scenario: Local file open stays detached
- **WHEN** `file.open_system` is dispatched for a local path
- **THEN** the command reports spawn success without waiting for the child or capturing SMB wait behavior

