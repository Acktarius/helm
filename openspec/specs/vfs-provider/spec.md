# vfs-provider Specification

## Purpose
TBD - created by archiving change phase-0-bedrock. Update Purpose after archive.
## Requirements
### Requirement: VPath round-trip
`VPath` MUST satisfy `parse(display(p)) == p` for valid paths.

#### Scenario: Property holds
- **WHEN** property tests generate valid `VPath` values
- **THEN** parsing the displayed form yields an equal path

### Requirement: Full VfsProvider method set
`VfsProvider` SHALL declare the ARCHITECTURE §5.2 method set (`list`, `metadata`, `read`, `write`, `mkdir`, `delete`, `rename`, `watch`, `capabilities`).

#### Scenario: Unsupported ops are typed errors
- **WHEN** a caller invokes a method the provider does not implement
- **THEN** the call returns `VfsError::Unsupported { op }` and MUST NOT panic

