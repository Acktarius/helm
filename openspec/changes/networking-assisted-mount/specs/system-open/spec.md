## ADDED Requirements

### Requirement: A validated SMB URL opens with the OS default handler

The system-opener port SHALL support canonical SMB URLs in addition to local
paths. Production SHALL pass the URL as one argument to the platform default
handler without shell joining or waiting for the child, and test doubles SHALL
record/refuse URL opens independently. Arbitrary caller-provided URLs MUST NOT
reach this port through the SMB assistance command; the command SHALL rebuild
and validate the URL from host and share fields first.

#### Scenario: SMB URL opens detached as one argument
- **WHEN** the SMB assistance command opens a valid canonical URL
- **THEN** the platform handler receives the whole URL as one argument and Helm reports launch without waiting for mount completion

#### Scenario: URL opener refusal stays typed
- **WHEN** the opener cannot start or a fake refuses the URL
- **THEN** the command returns a typed URL-open error and does not report a mounted share

