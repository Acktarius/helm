## MODIFIED Requirements

### Requirement: File operations are jobs, never blocking calls
Copy, move, delete, rename, mkdir, trash, create-file, and pack SHALL be submitted to a queue and executed on worker threads, returning a job identifier immediately. No caller SHALL block for the duration of a filesystem operation.

`ARCHITECTURE.md` §3 makes this a budget, not a preference: "the UI must never block on I/O". A blocking copy call is a frozen pane the first time a network mount is slow, and no amount of care at the call site fixes it afterwards.

#### Scenario: Submission returns before the work completes
- **WHEN** a copy of a large tree is submitted
- **THEN** submission returns a job identifier promptly, and the job is observable as running while bytes are still moving

#### Scenario: Queries are answerable while a job runs
- **WHEN** a job is running
- **THEN** job state and listing queries both answer without waiting for the job to finish

#### Scenario: Pack submission returns a job id promptly
- **WHEN** a pack of a large tree is submitted
- **THEN** submission returns a job identifier promptly while the archive is still being built

## ADDED Requirements

### Requirement: Pack job is a first-class engine request
The operation engine SHALL implement a pack job request whose destination is a single archive file path and whose sources are one or more paths. Execution MUST go through the VFS (no direct OS archive tools as the primary path). The job MUST participate in the same lifecycle, progress, conflict, error-policy, journal, and cancellation contracts as other file-operation jobs.

#### Scenario: Pack is observable like copy
- **WHEN** a pack job is submitted and runs to completion
- **THEN** job state transitions are queryable/observable and a clean run ends in a completed terminal state

#### Scenario: Pack uses VFS only
- **WHEN** a pack job executes
- **THEN** source reads and destination publish go through `VfsProvider` APIs (or archive helpers built on them), not a shell-out to system `zip`/`tar` binaries
