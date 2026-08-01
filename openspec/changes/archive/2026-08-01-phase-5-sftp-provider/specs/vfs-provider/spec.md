## ADDED Requirements

### Requirement: SFTP is a first-class reduced-capability provider
An SFTP-backed provider SHALL participate in `MountTable` resolution like any other
`VfsProvider`. Callers MUST branch on `Capabilities`, not provider type. Missing
watch MUST degrade to manual refresh semantics already defined for non-watch providers.

#### Scenario: Capabilities drive UI not type switches
- **WHEN** a frontend inspects capabilities at an SFTP mount path
- **THEN** it observes list/metadata/read (and watch false) without requiring an
  `if sftp` branch in product logic
