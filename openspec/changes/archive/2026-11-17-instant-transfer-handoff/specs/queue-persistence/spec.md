## ADDED Requirements

### Requirement: Prepared admission preserves durable acceptance
Request encoding MAY be prepared before confirmation without queuing a job, changing the durable queue or mutating source/destination storage. Accepting that prepared request SHALL durably record its exact intent before returning a job id. The worker SHALL scan and durably commit its complete plan before any item mutates storage. A prepared request SHALL belong to its originating engine and be consumable at most once. Existing journals and native path fidelity SHALL remain readable without lossy conversion.

#### Scenario: Preview is abandoned
- **WHEN** a prepared transfer is cancelled without confirmation
- **THEN** no job or durable queue record is created and storage is untouched

#### Scenario: Accepted intent survives before preparation finishes
- **WHEN** a process stops after prepared admission returns but before its worker commits the plan
- **THEN** recovery retains the exact accepted request, waits for explicit resume and can prepare it again

#### Scenario: Journal write fails during acceptance
- **WHEN** durable recording of a prepared request fails
- **THEN** acceptance returns an error and no job executes

### Requirement: Shared-parent intents have an explicit compact format
A captured directory transfer SHALL persist one source parent, exact native child names, operation and destination rather than a full path object per child. The writer SHALL durably declare format 7 before that request, lazily in the same acceptance write. Existing format-1 through format-6 journals and ordinary request shapes SHALL remain readable. A compact request without its declaration or with malformed/empty/path-component child names SHALL be refused. Compaction SHALL retain live compact intents and exact native names; retired history SHALL keep its original source count while trimming names.

#### Scenario: Older readers encounter the new intent
- **WHEN** a format-6-or-earlier reader encounters a compact-intent journal
- **THEN** it refuses the format-7 boundary instead of silently dropping the accepted request

#### Scenario: Compact intent survives compaction
- **WHEN** compaction overlaps acceptance of a compact intent
- **THEN** replay retains its version declaration and exact request; retired history retains the full source count
