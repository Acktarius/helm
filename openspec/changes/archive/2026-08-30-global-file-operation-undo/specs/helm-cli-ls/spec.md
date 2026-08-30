## ADDED Requirements

### Requirement: helm-cli queries and executes global undo
`helm-cli undo` SHALL open the configured durable queue, query global undo
status, dispatch `file.undo` when ready, wait for the reverse job, and report
its domain outcome. Empty, busy, unsupported, stale, or failed undo SHALL exit
non-zero with the typed actionable reason.

#### Scenario: Headless copy undo removes the copied output
- **WHEN** the CLI completes a copy in a persistent queue and `helm-cli undo` runs against that queue
- **THEN** the copied output is absent, the source is byte-identical, and the command exits zero

#### Scenario: Headless overwrite undo restores bytes
- **WHEN** a CLI copy replaces a destination and global undo completes
- **THEN** the destination contains its exact pre-copy bytes

#### Scenario: Headless stale refusal preserves change
- **WHEN** a copied destination is externally changed before `helm-cli undo`
- **THEN** the command exits non-zero and the changed destination remains byte-identical
