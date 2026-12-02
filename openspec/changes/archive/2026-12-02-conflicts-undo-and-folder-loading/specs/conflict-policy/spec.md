## MODIFIED Requirements

### Requirement: Every job carries a conflict policy chosen by its submitter
A job SHALL be submitted with one of: ask, overwrite, overwrite-older, skip, rename, or fail. The engine SHALL NOT supply a default that silently does more or less than the caller asked for.

A non-interactive caller that submits ask without an answering process will park; that state SHALL remain visible rather than being hidden as a hang.

#### Scenario: Each policy behaves as named
- **WHEN** a job meeting an existing destination is run once under overwrite, skip, rename and fail
- **THEN** overwrite replaces the destination, skip leaves it and records the item skipped, rename writes beside it under a new name, and fail records the item failed

#### Scenario: Ask parks rather than guessing
- **WHEN** a job whose policy is ask meets a collision
- **THEN** it enters the awaiting-decision state and remains there until a decision arrives

#### Scenario: Conditional overwrite preserves nonolder destinations
- **WHEN** overwrite-older meets a regular file with the same or a later modification time
- **THEN** it leaves that destination unchanged and records the item skipped

## ADDED Requirements

### Requirement: Conditional overwrite replaces only older regular files
Helm SHALL support OverwriteOlder as a serializable conflict decision and submit-time policy. For copy/move regular-file collisions with known timestamps, it SHALL replace a destination only when its freshly read modification time is strictly earlier than the source's. Equal/newer destinations SHALL be skipped. Missing timestamps, unavailable metadata or unsupported entry types SHALL never authorize replacement. Availability SHALL explain when this answer cannot be offered for the displayed question. Apply-to-all SHALL reevaluate every subsequent collision and remain scoped to the job, including after journal recovery.

#### Scenario: Mixed timestamps under one decision
- **WHEN** OverwriteOlder applies to destinations older than, equal to, and newer than their source files
- **THEN** only the older destination is replaced and the equal/newer entries remain byte-identical and are counted skipped

#### Scenario: Unknown facts and changed facts fail closed
- **WHEN** timestamp or regular-file evidence is unavailable, or an older destination becomes newer before execution
- **THEN** unknown evidence cannot authorize replacement and a newly newer destination is preserved

#### Scenario: Every frontend reaches the same behavior
- **WHEN** CLI, TUI or desktop chooses OverwriteOlder for a parked job
- **THEN** the shared decision reaches the engine and no frontend compares timestamps or performs the write itself
