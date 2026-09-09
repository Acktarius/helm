## ADDED Requirements

### Requirement: Transfer observation is engine-owned and truthful
The engine SHALL expose bounded operation route/phase/unit metadata, explicit known or unknown totals, optional current-file identity/path/bytes, and separate succeeded/skipped/failed/pending file counts. Metadata SHALL describe the accepted operation independently of current frontend pane paths. Preparation, transferring and finalization SHALL remain distinguishable from terminal completion; existing job states, controls, conflict policy, recovery and cancellation semantics SHALL remain intact.

#### Scenario: Navigation cannot change a transfer destination
- **WHEN** the user navigates elsewhere while an accepted copy runs
- **THEN** queried source/destination still describe the accepted copy

#### Scenario: Zero-byte files are known work
- **WHEN** a job copies known empty files
- **THEN** byte totals can be known zero, file outcomes advance truthfully, and completion is not inferred from an unknown denominator

#### Scenario: Rename has no invented throughput
- **WHEN** a move completes through a same-filesystem rename
- **THEN** observation reports its actual phase/item outcome without fabricated copied bytes or transfer speed

### Requirement: Transfer timing uses bounded monotonic samples
The engine SHALL derive rate and approximate remaining time from bounded recent byte/time samples using an injectable monotonic clock. Sample storage SHALL be capped at 32 samples over five seconds, with at least two samples spanning 250ms required for a rate. Pauses/conflicts SHALL not count as transfer intervals; resume/item-provider transitions/recovery SHALL reset rate sampling. Rate/ETA SHALL be absent after five seconds without fresh transfer work, or when queued, paused, blocked, finalizing or lacking a known byte total for ETA. Elapsed time SHALL measure time since execution started in the current process including pauses, with unknown pre-recovery duration explicit.

#### Scenario: Opening Details does not restart elapsed time
- **WHEN** a running job is inspected by a newly opened view
- **THEN** elapsed time comes from execution start and not from view creation

#### Scenario: Resume does not reuse a stale estimate
- **WHEN** a long pause ends
- **THEN** rate/ETA remain unavailable until fresh qualifying samples exist and paused duration cannot reduce the reported transfer rate

#### Scenario: A stalled provider expires estimates without extra work events
- **WHEN** the stepped clock advances beyond sample freshness with no transferred bytes
- **THEN** a query reports rate/ETA unavailable without emitting timer-driven progress events

### Requirement: File observation windows have bounded retention
The engine SHALL expose file outcomes through windows capped at 128 rows, with total counts, retained ranges, generation and explicit expired/unavailable results. Completed observation retention SHALL be capped at 1,024 entries per job and 8,192 engine-wide; eviction SHALL remove oldest observations and never the separately stored current item. Pending rows SHALL reuse existing plan state without duplicating a whole plan. Existing durable failure and recovery data SHALL remain intact; unavailable post-restart observations MUST NOT be reconstructed as fabricated success or pending states.

#### Scenario: Large jobs keep observation bounded
- **WHEN** a 100,000-item job completes and consumers query 128 file rows
- **THEN** response and added observation storage stay within their caps and evicted detail is explicitly identified

#### Scenario: Recovery preserves execution truth without invented details
- **WHEN** an old journal is opened without transfer samples or retained outcome observations
- **THEN** supported recovered facts remain inspectable, unsupported detail/timing is unavailable, and no work resumes automatically

### Requirement: Operation observation preserves deterministic work accounting
Current-file counters SHALL update through existing generic and native segment/chunk accounting, including copy-then-delete moves. Progress invalidation SHALL continue to follow item completion and byte thresholds rather than per-job timers or detail-table rows. Observation work SHALL remain bounded per update and SHALL not hold workspace/listing locks across provider I/O.

#### Scenario: Observation does not amplify transfer events
- **WHEN** the same stepped fixture runs with and without an open detail consumer
- **THEN** equivalent byte/item boundaries produce the same progress emission sequence and no per-file-list notification fan-out

### Requirement: Queue inspection separates ordering from byte progress
The engine SHALL provide independently paged unfinished and terminal views, fixed-size state counts/featured IDs, stable submission/terminal order and an ordering generation that changes on membership/order changes rather than byte progress. Terminal issue acknowledgement SHALL be session-scoped, versioned and separate from execution state; later failures SHALL remain unreviewed and existing error records SHALL not be deleted by acknowledgement.

#### Scenario: An older active job survives a history limit
- **WHEN** terminal history grows beyond one page
- **THEN** every unfinished job remains reachable through Active independently of history pagination

#### Scenario: Acknowledging earlier issues cannot hide new failures
- **WHEN** an acknowledgement names a previously observed issue version and another failure has since arrived
- **THEN** the newer issue remains unreviewed and neither recorded failure nor execution state is cleared
