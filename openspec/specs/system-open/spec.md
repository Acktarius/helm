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

