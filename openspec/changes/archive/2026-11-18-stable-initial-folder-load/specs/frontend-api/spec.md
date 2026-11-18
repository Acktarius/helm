## ADDED Requirements

### Requirement: Listing windows identify initial directory-read progress
`WindowResult` SHALL expose optional `initial_read_count`, a nonnegative landed-entry count independent of filters and hidden-entry visibility, while an uncached initial directory enumeration is active. It SHALL be absent for terminal reads, refreshes backed by a successfully completed snapshot, bare table windows and Find results. Missing fields from older producers SHALL decode compatibly. Partial rows SHALL remain queryable and bounded through the headless API.

#### Scenario: Initial and cached windows are distinguishable
- **WHEN** clients query a streaming first read and a streaming refresh of a complete snapshot
- **THEN** only the first read carries an initial-read count, including zero before any entries land

#### Scenario: Legacy windows remain readable
- **WHEN** a window lacks the new field
- **THEN** it decodes successfully and consumers can retain their existing presentation behavior

#### Scenario: Terminal reads clear initial progress
- **WHEN** a read completes, fails or is cancelled
- **THEN** it carries no active initial-read count and preserves its existing lifecycle/error facts
