## ADDED Requirements

### Requirement: Cached drive inspection preserves unavailable network mounts
The cached drive inspection SHALL retain a network entry with unknown capacity and the
typed per-drive unavailability error when the OS enumerates a network mount but the
existing metadata/read-directory inspection deterministically cannot access its root.
A successful inspection SHALL be a cached reachable fact. A
failure whose meaning is inconclusive SHALL remain Unknown rather than being called
offline. No caller reading the cache SHALL repeat the filesystem probe.

#### Scenario: Disconnected mapped drive remains visible
- **WHEN** native enumeration identifies a network root and its access inspection returns a deterministic unavailable error
- **THEN** the snapshot contains that network entry with no capacity and the matching typed error

#### Scenario: Healthy network drive is cached reachable
- **WHEN** metadata and directory inspection succeed for an enumerated network root
- **THEN** the cached entry supplies a reachable fact and repeated cache reads perform no new inspection

#### Scenario: Sibling failure does not poison healthy network drive
- **WHEN** one network root is unavailable and another is reachable in the same probe
- **THEN** both entries remain, only the failed root carries the unavailability fact, and the successful root keeps its capacity when known
