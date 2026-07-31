## MODIFIED Requirements

### Requirement: Every operation goes through the VFS
The engine SHALL perform permanent filesystem create/read/write/delete/rename work through `VfsProvider`, and SHALL NOT call platform filesystem APIs for those operations or branch on which provider it holds.

**Exception — trash:** moving a path into the OS trash SHALL go through the `helm-platform` trash port, not through `VfsProvider::delete`. The engine MAY resolve VPaths to OS paths for that call but MUST NOT permanently delete on the trash path.

#### Scenario: The engine runs against an in-memory provider
- **WHEN** the engine executes non-trash jobs against `FakeVfs`
- **THEN** every such operation succeeds through the trait with no real filesystem involved

#### Scenario: No provider-specific branching for VFS work
- **WHEN** the engine source is inspected for permanent file operations
- **THEN** it contains no branch on concrete provider type and no direct `std::fs` call on those operation paths

#### Scenario: Trash does not use VFS delete
- **WHEN** a trash job item executes
- **THEN** the platform trash port is invoked and `VfsProvider::delete` is not
