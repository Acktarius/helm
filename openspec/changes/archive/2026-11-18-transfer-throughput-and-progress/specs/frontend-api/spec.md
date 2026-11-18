## ADDED Requirements

### Requirement: Transfer facts separate skipped work and measured file rates
Progress SHALL add an optional skipped-byte-work fact and timing SHALL add an optional measured files-per-second fact. Missing legacy fields SHALL deserialize as unavailable. Existing transferred counters and job states SHALL retain their meanings. Schema snapshots, generated bindings and CLI/desktop/TUI consumers SHALL change together; rates SHALL remain engine-owned.

#### Scenario: Old transfer facts remain readable
- **WHEN** a legacy observation or progress record lacks the additive fields
- **THEN** readers retain existing facts and report the new facts unavailable rather than guessing zero
