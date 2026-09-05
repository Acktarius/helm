## ADDED Requirements

### Requirement: Explicit SMB Open requires an exact share match
Interactive Open, saved connect and startup reconnect SHALL reuse an existing mount only when canonical structured server and share identity match the requested endpoint. An existing sibling share or similarly named host/share MUST NOT satisfy the request. The platform SHALL preserve authoritative SMB endpoint data from mount sources or GVfs/UNC identities through core projection; display labels MUST NOT be parsed as authority.

#### Scenario: Public is not Storage
- **WHEN** Storage is mounted and an Open requests Public on the same server
- **THEN** Storage is not reused and the OS is asked to connect Public unless Public itself is already mounted

#### Scenario: Similar names do not match
- **WHEN** mounted endpoints differ by a host or share prefix/suffix
- **THEN** matching does not treat those endpoints as equal

#### Scenario: Endpoint metadata is unavailable
- **WHEN** a network mount has no trustworthy SMB endpoint identity
- **THEN** it remains openable by Location id but is not claimed as a match for an explicit SMB endpoint
