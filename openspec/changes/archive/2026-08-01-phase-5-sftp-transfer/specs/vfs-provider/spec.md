## MODIFIED Requirements

### Requirement: SFTP is a first-class reduced-capability provider
An SFTP-backed provider SHALL participate in `MountTable` resolution like any other
`VfsProvider`. Callers MUST branch on `Capabilities`, not provider type. Missing
watch MUST degrade to manual refresh semantics already defined for non-watch providers.
Write, mkdir, delete, and rename MUST be advertised when implemented so the
operation engine can schedule ordinary copy/move/delete jobs against SFTP mounts.

#### Scenario: Capabilities drive UI not type switches
- **WHEN** a frontend inspects capabilities at an SFTP mount path
- **THEN** it observes list/metadata/read/write/mkdir/delete/rename (and watch false)
  without requiring an `if sftp` branch in product logic

#### Scenario: Engine copies using capabilities only
- **WHEN** a copy job targets a path on an SFTP mount
- **THEN** the engine uses `VfsProvider` read/write through the mount table without
  a provider-type special case
