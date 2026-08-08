# vfs-provider Specification (delta)

## ADDED Requirements

### Requirement: Optional same-provider fast copy
`VfsProvider` SHALL offer an optional same-provider fast-copy operation whose
default implementation reports unsupported, advertised through `Capabilities`.
The operation copies a source file into a staged destination artefact in bounded
segments, reporting progress per segment. Providers that do not implement it are
unaffected; the mounted facade SHALL remain path-honest, advertising fast copy
only where the resolved backing provider advertises it.

#### Scenario: Default is unsupported
- **WHEN** a provider without a fast-copy implementation is asked for its capabilities
- **THEN** fast copy is not advertised and callers negotiate the generic streaming path

#### Scenario: Mounted facade stays path-honest
- **WHEN** a mount table resolves a path to a provider that does not advertise fast copy
- **THEN** the facade does not advertise fast copy for that path even if another mounted provider does
