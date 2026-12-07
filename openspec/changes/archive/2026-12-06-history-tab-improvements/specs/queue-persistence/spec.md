## MODIFIED Requirements

### Requirement: The journal is compacted so it stays bounded
The journal SHALL be rewritten without the records finished jobs no longer need when it is opened at or above 32 MiB, when it holds more finished jobs than the history retention policy's job limit, when the policy has an age limit and any unpinned finished job is older than it, when live history-dismissal records are present, when the retention policy is changed while the journal is open, or after a job finishes once it has grown past 32 MiB and doubled since its last compaction. The retention policy SHALL consist of a job limit and an optional age limit in days, supplied by the host when the journal is opened and when the user changes it; a host that supplies none SHALL get 1,000 jobs and 90 days. A compacted journal SHALL replay every unfinished job, every job a pending overwrite backup depends on, the undo slot and pending backups exactly as the uncompacted journal would. Dismissed jobs and unpinned finished jobs older than the age limit SHALL be dropped. Among remaining finished jobs, the newest jobs up to the job limit SHALL be kept as summaries carrying their request's kind, first path, destination and path count, state, totals, counters, finish time, durable issue acknowledgement, retry links and recorded failed items, with no plan and no other per-file detail; older finished jobs SHALL be dropped. Records a later `Submitted` for the same job supersedes SHALL be dropped. Compaction SHALL write and sync a complete copy beside the journal and replace the journal by rename, SHALL be skipped while an undo is being submitted, and a failure to compact SHALL leave the journal as it was. A compacted journal declares format 5 unless it carries newer-format records (such as format 10 history lifecycle records or failed-item records), in which case it declares the newest such format so older readers refuse it.

An append-only journal that keeps every finished job grows without bound: one 135,311-file move journals every path three times, and a journal reached 761 MB on a nearly full system disk before a write to it failed. Replaying it also cost every startup the time to parse all of it.

#### Scenario: Finished jobs shrink to summaries
- **WHEN** a journal holding more finished jobs than the job limit is compacted and reopened
- **THEN** the newest jobs up to the limit read with the same state, route, totals, counters and failed items as before, other per-file rows are reported unavailable rather than invented, older ones are absent, and new job ids continue past every id the journal held

#### Scenario: Unfinished work is untouched
- **WHEN** a journal holding a parked or interrupted job and a ready undo slot is compacted and reopened
- **THEN** that job, its plan and checkpoints, and the undo slot are reconstructed exactly as without compaction, and the undo still reverses what its job did

#### Scenario: An interrupted compaction changes nothing
- **WHEN** the process dies after writing part of the compacted copy
- **THEN** the next open recovers the original journal and discards the partial copy

#### Scenario: The age limit can be switched off
- **WHEN** the retention policy has no age limit and the journal holds finished jobs a year old, fewer than the job limit
- **THEN** opening the journal keeps all of them

#### Scenario: Lowering the job limit applies at once
- **WHEN** the job limit is lowered from 1,000 to 10 while 40 finished jobs are in History
- **THEN** History holds the newest 10 immediately and after reopen, and active work and the undo slot are unchanged

## ADDED Requirements

### Requirement: Failed items of finished jobs are journaled
When a job reaches a terminal state with one or more failed items, the journal SHALL durably record, before the terminal state is reported, those items' source path, target path and failure reason, at most 1,000 per job, together with the job's total failure count. The record SHALL use a new journal format version declared before its first use; a reader that does not understand it MUST refuse the journal. Jobs recovered on open SHALL report their recorded failures through the same job-error queries as before the restart. A job read from an older journal with failures but no failed-item record SHALL report its failures as unavailable rather than as an empty list.

#### Scenario: Failures survive a restart
- **WHEN** a copy finishes with three failed files and the queue is reopened
- **THEN** the job reports the same three failed files with their reasons

#### Scenario: Failures survive compaction
- **WHEN** a journal holding that job is compacted and reopened
- **THEN** the job still reports the same three failed files with their reasons

#### Scenario: Large failure lists are capped honestly
- **WHEN** a delete finishes with 5,000 failed files
- **THEN** 1,000 failed items are recorded, and the job reports 5,000 failures of which 1,000 are listed

#### Scenario: Older journals do not invent an empty list
- **WHEN** a journal written before this change holds a job that finished with failures
- **THEN** the job opens normally and reports its failure details as unavailable

#### Scenario: Older builds refuse the new format
- **WHEN** a Helm build that predates this change opens a journal containing failed-item records
- **THEN** it refuses the unsupported version
