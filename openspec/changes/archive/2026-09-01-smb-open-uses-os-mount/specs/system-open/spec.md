## MODIFIED Requirements

### Requirement: A validated SMB URL opens with the OS default handler

The system-opener port SHALL support canonical SMB URLs and structured mount
argv in addition to local paths. For SMB assistance, production SHALL spawn
the planner's structured mount argv (Linux: `gio` with arguments `mount` and
the canonical URL) without shell joining, capture stderr, wait until the
child exits or the interactive bound (five minutes), and report a typed
failure when the child exits non-zero or prints an error unless a matching
network Location is listed. Local `file.open_system` MUST remain detached and
MUST NOT wait. Arbitrary caller-provided URLs MUST NOT reach this port
through the SMB assistance command; the command SHALL rebuild and validate
the URL from host and share fields first. Test doubles SHALL record, refuse,
or fail URLs and mount argv with a configured reason without spawning.

#### Scenario: SMB mount argv opens as structured arguments
- **WHEN** the SMB assistance command opens a valid plan and the mount process starts without an error
- **THEN** the platform receives the planner argv as separate arguments, including the whole URL as one argument

#### Scenario: Early opener or GVfs failure stays typed
- **WHEN** the mount argv exits non-zero or prints an error within the wait bound and no matching network Location is listed
- **THEN** the command returns a typed URL-open error containing that reason and does not report success

#### Scenario: URL opener refusal stays typed
- **WHEN** the mount process cannot start or a fake refuses the URL
- **THEN** the command returns a typed URL-open error and does not report a mounted share

#### Scenario: Local file open stays detached
- **WHEN** `file.open_system` is dispatched for a local path
- **THEN** the command reports spawn success without waiting for the child or capturing SMB wait behavior
