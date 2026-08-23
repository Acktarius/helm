## MODIFIED Requirements

### Requirement: Enumeration results are cached and explicitly refreshable
Drive enumeration SHALL be cached rather than recomputed per call, and SHALL expose an explicit refresh. Shared handles to one cache MUST publish one common snapshot. A potentially blocking native probe MUST NOT hold the snapshot lock used by cache-only readers, and concurrent first reads MUST share one underlying probe. This replaces the previous behavior where the Windows path probed `A:` through `Z:` with a filesystem existence check on **every** call, and prevents background startup hydration from blocking pane-chrome reads.

#### Scenario: Repeated reads do not re-probe
- **WHEN** drive enumeration is read repeatedly without an explicit refresh
- **THEN** the underlying per-drive probing runs once, not once per read

#### Scenario: Refresh observes a change
- **WHEN** the drive set changes and an explicit refresh is requested
- **THEN** the newly available mount root appears in the enumeration

#### Scenario: Cache-only read stays immediate during a probe
- **WHEN** one shared cache handle is blocked inside its first native probe and another handle performs a cache-only read
- **THEN** the cache-only read returns the current empty snapshot state without waiting for the native probe

#### Scenario: Concurrent first reads share work
- **WHEN** two shared cache handles request an uncached ordinary read concurrently
- **THEN** both receive the published snapshot from exactly one underlying native probe
