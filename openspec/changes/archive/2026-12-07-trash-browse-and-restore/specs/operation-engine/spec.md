## ADDED Requirements

### Requirement: Restore and purge from trash are queued jobs
The engine SHALL accept a trash-restore job request and a trash-purge job request. Each SHALL name a bounded list of trash item references, each made of a key and an identity proof. A restore request SHALL carry a destination: the original path, or a captured local folder. The engine SHALL plan one item per reference and SHALL execute every item through the `helm-platform` trash port.

These jobs SHALL use the ordinary progress, pause/cancel between items, failure window, checkpoint, journal, crash recovery and listing invalidation. For a restore collision, the item SHALL park through the existing conflict contract and offer Skip, Rename and Fail, never Overwrite. A recovered job SHALL re-verify each remaining item's identity before it acts.

#### Scenario: Restore job reports per-item outcomes
- **WHEN** a restore job over three FakeTrash items runs, and one of the items was removed from the fake beforehand
- **THEN** two items are restored, one is recorded as `MissingOrSpent`, and the job completes with errors

#### Scenario: Collision parks without overwrite choice
- **WHEN** a restore item's destination is occupied
- **THEN** the job parks and its available decisions exclude Overwrite

#### Scenario: Interrupted purge resumes without repeating
- **WHEN** the process stops after some purge items checkpoint and the queue reopens and is resumed
- **THEN** completed items are not attempted again, and the remaining items re-verify identity before deletion

## MODIFIED Requirements

### Requirement: Every operation goes through the VFS
The engine SHALL perform permanent filesystem create/read/write/delete/rename work through `VfsProvider`, and SHALL NOT call platform filesystem APIs for those operations or branch on which provider it holds.

**Exception — trash:** moving a path into the OS trash, restoring an item out of it, and permanently purging an item from it SHALL go through the `helm-platform` trash port, not through `VfsProvider`. The engine MAY resolve VPaths to OS paths for those calls. It MUST NOT call `VfsProvider::delete` on the trash, restore or purge path.

#### Scenario: The engine runs against an in-memory provider
- **WHEN** the engine executes non-trash jobs against `FakeVfs`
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
