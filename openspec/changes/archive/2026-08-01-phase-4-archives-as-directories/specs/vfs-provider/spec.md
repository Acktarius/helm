## ADDED Requirements

### Requirement: Mounted facade capabilities are path-honest
`MountedProvider` (or the shared mounted facade over a mount table) SHALL expose a path-scoped capability query that returns the capabilities of the provider selected by resolving that path. The pathless `VfsProvider::capabilities` method on that facade SHALL NOT report the first mount alone when multiple mounts exist; it SHALL report a conservative aggregate (intersection of registered mounts) so callers never assume a capability that some reachable mount lacks.

#### Scenario: Path-scoped caps match archive mount
- **WHEN** a local mount and a zip mount are registered and capabilities are queried for a path under the zip mount
- **THEN** the path-scoped result reports the zip provider’s capabilities (including `watch: false`)

#### Scenario: Pathless caps do not claim first-mount-only
- **WHEN** mounts with differing capability flags are registered
- **THEN** pathless `capabilities()` does not equal solely the first mount’s flags whenever another mount has a stricter set

### Requirement: Mount table supports unmount
`MountTable` SHALL allow removing a previously registered mount by its mount-point `VPath` so archive auto-mounts can be torn down when unused.

#### Scenario: Unmount removes prefix
- **WHEN** a mount at `/data/backup.zip` is unmounted
- **THEN** resolving `/data/backup.zip/photos` no longer selects that archive provider (it resolves via a shorter prefix or returns `NoMount` as appropriate)
