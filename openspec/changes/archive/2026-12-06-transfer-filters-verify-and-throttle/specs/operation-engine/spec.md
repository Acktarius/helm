## ADDED Requirements

### Requirement: Copy and move requests carry transfer options
`JobRequest::Copy`, `Move`, `CopyTo` and `MoveTo` SHALL carry `TransferOptions { filter, verify, speed_limit }`. Their defaults (no filter, no verification, no per-job limit) SHALL reproduce the behaviour before this change exactly. The options SHALL be fixed at acceptance, except for the per-job speed limit, which the speed-limit command may change. The options SHALL be visible in job queries as bounded data: pattern lists within their caps, the verify flag, and the limit in bytes per second.

#### Scenario: Default options change nothing
- **WHEN** the existing copy, move, conflict and recovery suites run with default transfer options
- **THEN** their plans, outcomes, progress emissions and undo receipts are identical to before this change

#### Scenario: Options are queryable
- **WHEN** a filtered, verified, limited copy is queried while running
- **THEN** the job query returns its filter lists, `verify = true` and its current limit

## MODIFIED Requirements

### Requirement: Copy items negotiate the provider fast path
For each copy item the engine SHALL consult the resolved provider's capabilities
and use the fast-copy operation when source and destination resolve to the same
provider advertising it, otherwise the generic streaming loop. Two exceptions
SHALL always use the generic streaming loop: an item of a job submitted with
verification, and an item that starts while a per-job or global speed limit
applies to it. A fast-path failure (unsupported, cross-device, runtime error)
SHALL fall back to the generic loop for that item exactly once, silently —
recorded at debug detail, never as an item error or a job failure. Pause and
cancel SHALL be honoured within the same bounded delay on the fast path
(control checked at least once per segment), and per-job progress SHALL keep
reporting on the fast path with segment granularity.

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

#### Scenario: Verified and limited items stream
- **WHEN** a copy between two paths on one local provider advertising fast copy is submitted with verification, or starts under a speed limit
- **THEN** its items use the generic streaming loop and report that mechanism
