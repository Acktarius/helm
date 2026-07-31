## MODIFIED Requirements

### Requirement: File operations are jobs, never blocking calls
Copy, move, delete, rename, mkdir, trash, and create-file SHALL be submitted to a queue and executed on worker threads, returning a job identifier immediately. No caller SHALL block for the duration of a filesystem operation.

`ARCHITECTURE.md` §3 makes this a budget, not a preference: "the UI must never block on I/O". A blocking copy call is a frozen pane the first time a network mount is slow, and no amount of care at the call site fixes it afterwards.

#### Scenario: Submission returns before the work completes
- **WHEN** a copy of a large tree is submitted
- **THEN** submission returns a job identifier promptly, and the job is observable as running while bytes are still moving

#### Scenario: Queries are answerable while a job runs
- **WHEN** a job is running
- **THEN** job state and listing queries both answer without waiting for the job to finish

## ADDED Requirements

### Requirement: Create-file publishes an empty file through VFS
The operation engine SHALL accept a create-file job naming one target path. Execution MUST publish an empty regular file through `VfsProvider::write` (or an equivalent VFS create that yields a zero-byte file) and MUST NOT call platform filesystem APIs outside the provider. If the path already exists, the item MUST fail without replacing the occupant when the job uses `ConflictPolicy::Fail`.

#### Scenario: Empty file appears after a clean create
- **WHEN** a create-file job targets a missing path under Fail policy
- **THEN** the job completes and the path exists as a zero-byte file

#### Scenario: Existing path fails without replacement
- **WHEN** a create-file job targets a path that already exists under Fail policy
- **THEN** the item fails, the existing content is unchanged, and no staging artefact remains
