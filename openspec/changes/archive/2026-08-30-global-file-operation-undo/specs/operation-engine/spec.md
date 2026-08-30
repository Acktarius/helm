## ADDED Requirements

### Requirement: Runner outcomes produce semantic undo receipts
For each completed mutating plan item, the engine SHALL durably record the
actual semantic effect and any proof, identity, backup tag, or trash receipt
needed to reverse it. The receipt MUST be derived from execution outcome, not
from the planned request, and MUST NOT include an item that did not mutate the
filesystem.

#### Scenario: Skipped copy has no receipt effect
- **WHEN** conflict policy skips an existing copy destination
- **THEN** the completed item records no created or replaced undo effect

#### Scenario: Overwrite records its backup before publication
- **WHEN** an overwrite moves the old destination to a provider-side backup
- **THEN** that exact backup tag is durable before the new destination is published

### Requirement: The engine plans and executes reverse jobs
The engine SHALL turn a ready undo receipt into one reverse job whose items
are ordered to unwind the recorded effects safely. It SHALL preflight guards
before mutation where possible and SHALL use provider calls that still refuse
stale proofs and collisions at the write boundary.

#### Scenario: Created tree reverses leaf-first
- **WHEN** a receipt contains created directories and their copied children
- **THEN** the reverse plan checks/removes children before attempting to remove their directories

#### Scenario: Undo uses ordinary job observation
- **WHEN** a reverse job runs
- **THEN** it appears in job queries and emits the same progress, terminal state, and bounded failures as other jobs
