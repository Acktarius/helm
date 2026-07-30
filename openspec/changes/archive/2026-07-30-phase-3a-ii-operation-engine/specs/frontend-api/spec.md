## ADDED Requirements

### Requirement: The wire carries a job surface
`Command` SHALL carry job submission and control — submit an operation, pause, resume, cancel, and resolve a conflict. `Query` SHALL carry job inspection — the queue's jobs, one job's state, and a bounded window over one job's recorded failures. `Event` SHALL carry a job variant.

Every addition SHALL be plain serialisable data, and job identifiers SHALL be opaque, exactly as tab identifiers are (ADR-0010): a caller names a job, never holds one.

#### Scenario: A job is drivable entirely over the wire
- **WHEN** a job is submitted, paused, resumed and cancelled using only commands, with its state read only through queries
- **THEN** every step succeeds and no additional interface is required

#### Scenario: Job identity is opaque
- **WHEN** a job identifier is inspected on the wire
- **THEN** it is an opaque value carrying no path, pointer, or process-local meaning

### Requirement: Job events are invalidation-shaped
A job event SHALL carry only the job's identity and enough monotonic state for a consumer to know its own view is stale. It SHALL NOT carry progress detail, item lists, or error text that a consumer could not recover by re-querying.

This is the same rule the listing events already follow, and for the same reason: a consumer that misses events must be able to catch up. A progress event carrying the only copy of a number makes the event stream load-bearing, and ADR-0004 requires that it never is.

#### Scenario: A missed job event is recoverable
- **WHEN** a consumer discards every job event and then queries the job
- **THEN** the query returns the job's current state, including progress and terminal outcome

#### Scenario: The payload carries no item content
- **WHEN** a job event is serialised
- **THEN** it contains no item list, no path list, and no error message

### Requirement: Conflict resolution crosses the boundary as data
A job awaiting a decision SHALL expose that decision's subject through a query, and SHALL be resolved by a command. No part of the conflict protocol SHALL require a callback, a channel, or any process-local reference.

This is the hardest case the transport-neutrality rule has faced: a prompt is naturally a call-and-wait, and the natural implementation is a closure the engine invokes. That design would work perfectly in-process and would foreclose the remote-core topology with every test still green.

#### Scenario: The conflict is readable and resolvable as plain data
- **WHEN** a job parks on a conflict and is then resolved
- **THEN** both the conflict as read and the resolution as sent are plain serialisable values

#### Scenario: No blocking call appears in the surface
- **WHEN** the public API surface is inspected
- **THEN** no command or query returns a value whose meaning depends on the caller being in the same process

### Requirement: v3 snapshot bump is explicit
The `helm-api` schema snapshot SHALL be updated in this same change to the v3 shapes — job identity, job submission and control commands, conflict resolution, job and job-error queries, and the job event — per the regression contract; the snapshot test MUST pass against the committed snapshot.

#### Scenario: Snapshot matches v3
- **WHEN** the schema snapshot test runs after this change
- **THEN** it passes, and any later unreviewed shape change fails it

#### Scenario: The generated frontend types follow
- **WHEN** the desktop frontend's types are regenerated from the snapshot
- **THEN** they include the job surface, and the frontend build fails if the snapshot and the frontend disagree
