## ADDED Requirements

### Requirement: CLI creates an empty file through the engine
`helm-cli` SHALL expose a `new-file` subcommand that submits a create-file job for a path through the operation engine (with the same queue/wait affordances as mkdir). After a clean completion the path MUST exist as a zero-byte file. If the path already exists, the command MUST exit non-zero and leave the occupant unchanged.

#### Scenario: New-file settles empty
- **WHEN** `helm-cli new-file` runs against a missing path with wait
- **THEN** it exits zero and the path exists with zero bytes

#### Scenario: New-file refuses an existing path
- **WHEN** `helm-cli new-file` targets an existing path
- **THEN** it exits non-zero and the existing content is unchanged
