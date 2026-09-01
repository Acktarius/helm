## MODIFIED Requirements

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
