## MODIFIED Requirements

### Requirement: Transfer timing uses bounded monotonic samples
The engine SHALL derive rate and approximate remaining time from bounded recent job-wide byte/file/time samples using an injectable monotonic clock. Sample storage SHALL be capped at 32 samples over five seconds, with at least two samples spanning 250ms required for a rate. Pauses/conflicts SHALL not count as transfer intervals; resume, a changed provider route and recovery SHALL reset rate sampling, while ordinary file boundaries on the same route SHALL retain job-wide samples. Rate/ETA SHALL be absent after five seconds without fresh transfer work, or when queued, paused, blocked, finalizing or lacking a known byte total for ETA. Elapsed time SHALL measure time since execution started in the current process including pauses, with unknown pre-recovery duration explicit.

#### Scenario: Opening Details does not restart elapsed time
- **WHEN** a running job is inspected by a newly opened view
- **THEN** elapsed time comes from execution start and not from view creation

#### Scenario: Resume does not reuse a stale estimate
- **WHEN** a long pause ends
- **THEN** rate/ETA remain unavailable until fresh qualifying samples exist and paused duration cannot reduce the reported transfer rate

#### Scenario: A stalled provider expires estimates without extra work events
- **WHEN** the stepped clock advances beyond sample freshness with no transferred bytes
- **THEN** a query reports rate/ETA unavailable without emitting timer-driven progress events

## ADDED Requirements

### Requirement: Resolved skipped work is distinct from transferred bytes
The engine SHALL expose skipped byte work separately from actual transferred bytes and SHALL use resolved work for overall completion where known. Unknown legacy skipped work SHALL remain unavailable. Rates SHALL measure actual transfer work across files and SHALL NOT include skipped bytes or rename estimates.

#### Scenario: Small files produce a job-wide rate
- **WHEN** many files individually finish within 250ms but job samples span at least 250ms
- **THEN** measured bytes/second and files/second become available without resetting at each file

#### Scenario: Skip All advances resolved work
- **WHEN** every known-size file is skipped
- **THEN** resolved byte work reaches the known total, transferred bytes remain zero and skipped file counts are truthful

### Requirement: Bulk skips preserve write-time conflict semantics
Skip All SHALL process bounded groups of independently confirmed non-mutating skips. A disappeared or uncertain target SHALL follow ordinary execution, and pause/cancel SHALL prevent further dispatch. Source summaries for a captured set of direct children SHALL identify their common parent.

#### Scenario: A removed collision is copied normally
- **WHEN** a target disappears before its Skip All item executes
- **THEN** the item follows the existing copy path rather than silently skipping absent output

#### Scenario: A skip batch can be stopped
- **WHEN** cancellation or pause arrives during a large Skip All job
- **THEN** no new batch is dispatched after the stop is observed and completed skips remain recoverable
