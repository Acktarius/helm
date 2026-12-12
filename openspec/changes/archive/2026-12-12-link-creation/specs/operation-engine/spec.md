## MODIFIED Requirements

### Requirement: File operations are jobs, never blocking calls
Copy, move, delete, rename, mkdir, trash, create-file, create-link, and pack SHALL be submitted to a queue and executed on worker threads, returning a job identifier immediately. No caller SHALL block for the duration of a filesystem operation.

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

#### Scenario: Create-link submission returns a job id promptly
- **WHEN** a create-link job for links on a slow SFTP mount is submitted
- **THEN** submission returns a job identifier promptly and the job is observable as running while links are still being created

## ADDED Requirements

### Requirement: CreateLinks is a first-class engine job
The operation engine SHALL execute `JobRequest::CreateLinks { kind, target_form, items }`, where each item names one target path and one link path, with the standard lifecycle, progress, pause, resume, cancel, journal and failure-decision semantics. The plan SHALL hold one item per link. Each item SHALL be checked against the kind rules and the same-provider rule before mutation. It SHALL be created through `VfsProvider::create_link` only, and SHALL NOT fall back to copying when a hard link crosses volumes. A refused item SHALL be recorded as a typed per-item failure and SHALL NOT end the job by default. For each created link, the runner SHALL record the actual effect from the execution outcome: a `LinkCreated` undo effect when the provider returned a guard, or an unavailable-undo barrier with a short plain reason when it did not.

#### Scenario: One job for a multi-item link request
- **WHEN** a create-link request for 300 selected files is submitted
- **THEN** exactly one job exists, reporting 300 items, and cancelling it partway starts no further item

#### Scenario: Cross-volume hard link does not copy
- **WHEN** a hard-link item's target and link folder are on different volumes
- **THEN** the item fails with the typed cross-device reason and no bytes are copied

#### Scenario: SFTP link records an undo barrier
- **WHEN** a create-link job completes on an SFTP mount
- **THEN** the links exist and the undo slot reports that Undo is unavailable for links on a remote connection
