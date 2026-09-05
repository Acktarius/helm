## ADDED Requirements

### Requirement: Native handoff path projection is lexical
Providers MAY project a virtual path to an exact native path for file handoffs. This projection SHALL perform only path translation and MUST NOT probe the filesystem, ownership markers, existence, permissions or file contents. Its default SHALL be Unsupported. Mounted providers SHALL delegate to the serving provider's lexical projection. A projected path SHALL NOT imply permission or existence; operation workers SHALL retain normal provider validation before accessing it.

#### Scenario: Special filenames do not cause native reads
- **WHEN** a handoff projects a local path resembling an internal undo backup
- **THEN** it produces the exact lexical path without reading an ownership marker

#### Scenario: Unsupported provider cannot silently probe
- **WHEN** a provider implements ordinary native path resolution but not lexical projection
- **THEN** a handoff reports projection unsupported rather than falling back to a method that may access storage
