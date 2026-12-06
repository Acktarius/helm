## ADDED Requirements

### Requirement: The queue window query filters History and reports status counts
The queue window query SHALL accept an optional History filter of a status group (`Problems`, `Completed`, `Cancelled`), a set of operation types and a path text, with the semantics of the engine's History inspection. A History reply SHALL carry the matching total and the number of matching jobs per status group for the current type and path filter. The filter SHALL be ignored for the Active view. An absent filter SHALL behave exactly as before this change, and a consumer that ignores the counts SHALL keep its current behaviour. The window size limit SHALL be unchanged.

#### Scenario: Filtered History window
- **WHEN** a consumer requests a History window with the `Problems` filter and `len = 10`
- **THEN** the reply holds at most 10 jobs, every one with failures, a total of the matching jobs and the per-status counts

#### Scenario: No filter keeps the old reply
- **WHEN** a consumer requests a History window without a filter
- **THEN** the jobs, order and total equal the reply before this change

### Requirement: Job rows carry operation type, paths and retry state
Each job row on the wire SHALL carry, in addition to its existing fields, its operation type group, a display source path (the first source) with the source count, a display destination when the operation has one, the job it retries if any, the newest job that retried it if any, and its retry availability: available with the number of items a retry would cover and the total failures, or unavailable with a typed reason. All additions SHALL be optional for older consumers. Rows read back from older journals SHALL report retry as unavailable with a failure-details-unavailable reason when they had failures.

#### Scenario: A failed copy row offers retry
- **WHEN** a copy finished with three recorded failed files
- **THEN** its row reports type copy, its first source and destination, and retry available for 3 of 3

#### Scenario: A retry links both ways
- **WHEN** job 411 is retried as job 412
- **THEN** job 412's row names 411 as the job it retries and job 411's row names 412 as its newest retry

### Requirement: Retry and reveal are plain-data commands
The API SHALL expose a `RetryFailed { job, dry_run }` command returning the new job id and the covered and total item counts, or the dry-run item list, or a typed refusal (not finished, not in History, nothing to retry, details unavailable, unsupported operation). The command registry SHALL expose `queue.retry_failed { job }` and `queue.reveal { job, which: source | destination, pane? }`. For `source`, reveal SHALL open the parent folder of the job's first source with the cursor on that item. For `destination`, reveal SHALL open the folder the operation wrote into with the cursor on the first source's counterpart there (for a rename, the new name in its folder). By default `source` uses the active pane and `destination` the other pane. Reveal SHALL leave the selection unchanged. When the item no longer exists, reveal SHALL open the nearest existing ancestor folder and report that the item is missing. When the location is unavailable, reveal SHALL fail with a typed error naming it and change no pane. Both commands SHALL appear in the Commands palette and be drivable from `helm-cli`.

#### Scenario: Reveal the source of a copy
- **WHEN** `queue.reveal` is invoked for a finished copy of `C:\Pictures\Lisbon\IMG_1.jpg` with `which = source` while the left pane is active
- **THEN** the left pane shows `C:\Pictures\Lisbon` with the cursor on `IMG_1.jpg` and the selection unchanged

#### Scenario: Reveal a destination that was deleted
- **WHEN** `queue.reveal` is invoked with `which = destination` and the destination folder no longer exists but its parent does
- **THEN** the other pane opens the parent and the reply reports the destination is missing

#### Scenario: Reveal the destination of a copy
- **WHEN** `queue.reveal` is invoked with `which = destination` for a copy of `C:\Pictures\Lisbon` into `E:\Backup\Pictures` while the left pane is active
- **THEN** the right pane shows `E:\Backup\Pictures` with the cursor on `Lisbon`

#### Scenario: Retry refusal is typed
- **WHEN** `RetryFailed` is invoked for a job with no recorded failed items
- **THEN** it returns the nothing-to-retry refusal and no job is submitted
