## MODIFIED Requirements

### Requirement: Every operation goes through the VFS
The engine SHALL perform permanent filesystem create/read/write/delete/rename work through `VfsProvider`, and SHALL NOT call platform filesystem APIs for those operations or branch on which provider it holds.

**Exception — trash:** moving a path into the OS trash, restoring an item out of it, and permanently purging an item from it SHALL go through the `helm-platform` trash port, not through `VfsProvider`. The engine MAY resolve VPaths to OS paths for those calls. It MUST NOT call `VfsProvider::delete` on the trash, restore or purge path.

**Exception — elevated retry:** the actions of an `ElevatedRetry` job SHALL be performed only by the one-shot helper reached through the `helm-platform` elevation port, never by the engine process and never through `VfsProvider`. The engine MAY resolve local VPaths to OS paths and take identity fingerprints through the local provider to build the request, and MUST NOT perform any of the requested mutations itself.

#### Scenario: The engine runs against an in-memory provider
- **WHEN** the engine executes non-trash, non-elevated jobs against `FakeVfs`
- **THEN** every such operation succeeds through the trait with no real filesystem involved

#### Scenario: No provider-specific branching for VFS work
- **WHEN** the engine source is inspected for permanent file operations
- **THEN** it contains no branch on concrete provider type and no direct `std::fs` call on those operation paths

#### Scenario: Trash does not use VFS delete
- **WHEN** a trash job item executes
- **THEN** the platform trash port is invoked and `VfsProvider::delete` is not

#### Scenario: Restore and purge use the trash port
- **WHEN** trash-restore and trash-purge job items execute against FakeTrash and FakeVfs
- **THEN** FakeTrash records the restore and purge calls, and FakeVfs records no delete or rename for them

#### Scenario: Elevated actions use only the elevation port
- **WHEN** an `ElevatedRetry` job runs against a fake elevation port
- **THEN** the port receives the manifest and no `VfsProvider` write, rename or delete call is made by the engine for its actions

## ADDED Requirements

### Requirement: Access-denied item failures carry elevation evidence
When an item fails, the engine SHALL record, in addition to its path and reason, the typed error kind, whether the provider is the local provider, the operation and stage that failed, the retry proof of that attempt, and the source, destination and conflict decision needed to reconstruct the exact action. This evidence SHALL be recorded only from the actual attempt, never inferred from error text, and SHALL be the only input to elevation eligibility.

#### Scenario: Evidence comes from the attempt
- **WHEN** a Move's copy lands and its source removal fails with access denied
- **THEN** the recorded failure identifies the source-removal stage, the access-denied kind and the landed copy, and its eligible action is exactly the source removal

#### Scenario: Error text alone is not evidence
- **WHEN** a provider reports a generic error whose message contains "denied"
- **THEN** the failure is not recorded as the access-denied kind

### Requirement: Elevated retries run as linked jobs
The engine SHALL execute an elevated retry as a separate `JobRequest::ElevatedRetry` job linked to its origin job, with ordinary lifecycle, progress, cancellation and bounded failure queries. While consent is pending the job SHALL be `Running` with an awaiting-approval phase. For a parked origin answered with `RetryElevated`, the origin SHALL stay parked until the linked job ends: a `Done` outcome completes the item and the origin continues; any other outcome re-parks the origin on the same item with a new generation and the outcome attached. For a finished origin, the origin's state and counts SHALL NOT change. A paused elevated job SHALL stop between actions or at the next chunk boundary through a control message to the helper.

#### Scenario: Parked origin continues after an approved retry
- **WHEN** a job parked on an access-denied failure is answered with `RetryElevated` and the fake elevation port approves and completes the action
- **THEN** the linked job ends `Completed`, the origin item is complete and the origin job continues with its next item

#### Scenario: Declined consent re-parks the origin
- **WHEN** a parked origin is answered with `RetryElevated` and consent is declined
- **THEN** the origin is parked on the same item with a new generation, the outcome `ConsentDeclined`, and skip, skip-all and abort still available

#### Scenario: A finished origin is unchanged
- **WHEN** eligible failures of a `CompletedWithErrors` job are retried with administrator rights and succeed
- **THEN** the origin job is still `CompletedWithErrors` and its failure window reports the linked job with `Done` for those items
