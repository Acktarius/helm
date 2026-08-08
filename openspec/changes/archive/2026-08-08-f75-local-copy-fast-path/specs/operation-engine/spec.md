# operation-engine Specification (delta)

## ADDED Requirements

### Requirement: Copy items negotiate the provider fast path
For each copy item the engine SHALL consult the resolved provider's capabilities
and use the fast-copy operation when source and destination resolve to the same
provider advertising it, otherwise the generic streaming loop. A fast-path
failure (unsupported, cross-device, runtime error) SHALL fall back to the generic
loop for that item exactly once, silently — recorded at debug detail, never as an
item error or a job failure. Pause and cancel SHALL be honoured within the same
bounded delay on the fast path (control checked at least once per segment), and
per-job progress SHALL keep reporting on the fast path with segment granularity.

#### Scenario: Same-provider large file takes the fast path
- **WHEN** a copy job runs between two paths on one local provider advertising fast copy
- **THEN** items copy via the fast path and job progress advances per segment

#### Scenario: Fallback is silent and singular
- **WHEN** an item's fast copy fails with the typed fallback signal
- **THEN** the item completes via the generic loop, the job records no error for it, and the fast path is not retried for that item

#### Scenario: Cancel interrupts a fast copy within the bounded delay
- **WHEN** cancel is requested while a large item is mid-fast-copy
- **THEN** the item stops within the segment-bounded delay and cancellation semantics (no orphan beyond the staged artefact cleanup) hold as on the generic path

#### Scenario: Fault-injected providers keep generic coverage
- **WHEN** an operation runs against a test provider without fast copy (FakeVfs)
- **THEN** the generic loop executes with fault schedules honored exactly as before this change
