## ADDED Requirements

### Requirement: A caller can validate a proposed destination before submitting
The API SHALL expose a query that answers whether a proposed destination can
receive a described transfer, and when it cannot, SHALL answer with a typed
reason rather than a free-text message. The query SHALL NOT create a job, write
anything, or change queue state.

The transfer request dialog has to refuse an unusable destination before a job
exists. Without a query it would either guess in the frontend — duplicating rules
the engine owns — or find out by submitting, which is exactly the failed job the
dialog exists to prevent.

#### Scenario: A usable destination validates
- **WHEN** a caller validates a writable destination directory for a described
  transfer
- **THEN** the query reports it as usable and no job has been created

#### Scenario: An unusable destination answers with a typed reason
- **WHEN** a caller validates a destination that cannot receive the transfer
- **THEN** the query reports it unusable with a typed reason the caller can
  present

#### Scenario: Validation has no side effects
- **WHEN** a destination is validated repeatedly
- **THEN** the queue, the filesystem and job state are unchanged

### Requirement: A caller can resolve a collision with a supplied name and a failure with a failure decision
The API SHALL carry a caller-supplied destination name on a conflict resolution,
and SHALL expose a resolution for a job parked on an item failure carrying one of
retry, skip, skip-all or abort. Both SHALL address the job by identifier and
SHALL be plain serialisable data, consistent with the existing rule that a parked
job is resolved by a command and never by a callback.

The supplied-name resolution SHALL NOT be able to carry apply-to-all, and the
type SHALL make that unrepresentable rather than validating it at runtime.

#### Scenario: A supplied name reaches the engine
- **WHEN** a frontend resolves a collision with a name the user typed
- **THEN** the command carries the job identifier and that name as data

#### Scenario: A failure decision reaches the engine
- **WHEN** a frontend resolves a job parked on a failure
- **THEN** the command carries the job identifier and one of retry, skip,
  skip-all or abort

#### Scenario: The impossible combination does not typecheck
- **WHEN** a caller attempts to construct a supplied-name resolution marked
  apply-to-all
- **THEN** no such value can be constructed

### Requirement: Parked-job queries report which decisions are available
A query about a parked job SHALL report which decisions are actually available
for the item it is parked on, and SHALL distinguish a decision that is
unavailable from one that is merely not yet chosen.

Retry is not safe for every failure of every operation kind. A frontend that
cannot tell which decisions apply will either offer a control that does nothing
or hide one that would have worked.

#### Scenario: An item that cannot be retried says so
- **WHEN** a job is parked on a failure whose item cannot be safely retried
- **THEN** the query reports retry as unavailable for that item

#### Scenario: A collision reports its own available decisions
- **WHEN** a job is parked on a collision
- **THEN** the query reports the resolutions available for it, including whether
  a supplied name is accepted

### Requirement: Exhaustive consumers are updated with the contract
Every consumer matching the conflict and error decision types exhaustively SHALL be updated in the same change as those types.
The serialization snapshot and the generated bindings SHALL be regenerated so
that the wire contract and its consumers cannot disagree.

The desktop, CLI and TUI all match these enums. A change that adds a member
without updating them does not compile, and that is the intended safety property
rather than an obstacle to work around.

#### Scenario: The snapshot reflects the new members
- **WHEN** the serialization snapshot test runs after the decision types gain
  their new members
- **THEN** the snapshot includes them and the generated bindings match

#### Scenario: Every exhaustive consumer handles the new members
- **WHEN** the workspace is built after the decision types change
- **THEN** the desktop, CLI and TUI all compile, each handling the new members
  explicitly

### Requirement: A headless caller can answer a parked job
The command surface SHALL let a non-interactive caller answer a parked job
without a graphical frontend, for both collisions and failures.

A parked job that only the desktop can answer would make the CLI unable to
complete a transfer the engine is capable of finishing, and the engine is
deliberately frontend-agnostic.

#### Scenario: The CLI resolves a parked collision
- **WHEN** a job parked on a collision is answered through the command-line
  interface
- **THEN** the job resumes according to that decision

#### Scenario: The CLI resolves a parked failure
- **WHEN** a job parked on an item failure is answered through the command-line
  interface
- **THEN** the job resumes according to that decision
