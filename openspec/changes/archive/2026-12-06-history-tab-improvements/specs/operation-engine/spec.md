## ADDED Requirements

### Requirement: Failed items of a finished job can be retried as a linked job
The engine SHALL offer to retry a terminal job's recorded failed items when the job is a copy, move, delete, move to Trash, attribute change, rename or folder creation and it has at least one recorded failed item. A retry SHALL submit a new job of the same operation, with the same conflict and error policies, containing only the recorded failed items, planned afresh against the current file system, so conflicts and refusals are decided again. The new job SHALL record which job it retries, and the original job SHALL record the newest job that retried it. Retry SHALL be refused, without submitting anything, when the job is not terminal, is no longer in History, has no recorded failed items, has failure details unavailable, or is an undo, archive pack or extract, split or combine job; the refusal SHALL carry a typed reason. When more failures happened than were recorded, a retry SHALL cover the recorded items and report how many it covers out of the total. A dry run SHALL report the items a retry would submit without submitting it. Submitting a retry SHALL acknowledge the original job's failures, so it no longer needs attention, while a dry run SHALL NOT. Retrying the same job again SHALL submit another new job.

#### Scenario: Retry copies only the failed files
- **WHEN** a 214-file copy finished with three failed files and the user retries it after the files became readable
- **THEN** a new copy job with exactly those three items runs to completion, it records that it retries the original job, and the original job records the new job

#### Scenario: A submitted retry settles the original's attention
- **WHEN** a job that finished with failed items and needs attention is retried
- **THEN** the original no longer needs attention, also after the queue is reopened, and it can still be retried again

#### Scenario: Retry of a running job is refused
- **WHEN** a retry is requested for a job that is still running
- **THEN** it is refused with a not-finished reason and no job is submitted

#### Scenario: Retry of an unsupported operation is refused
- **WHEN** a retry is requested for a finished archive pack job with failures
- **THEN** it is refused with an unsupported-operation reason and no job is submitted

#### Scenario: Capped failures are retried with an honest count
- **WHEN** a delete with 5,000 failures (1,000 recorded) is retried
- **THEN** the new job holds 1,000 items and the result reports 1,000 of 5,000

#### Scenario: Dry run submits nothing
- **WHEN** a retry is requested as a dry run
- **THEN** the items it would submit are reported and no job is added to the queue

### Requirement: History inspection filters by status, type and path
The terminal (History) view SHALL accept an optional filter of a status group, a set of operation types and a path text, and SHALL page, order and total only the jobs that match. Status groups SHALL be: Problems (failed, or finished with at least one failed item), Completed (finished with no failed item, skipped items allowed) and Cancelled. Operation types SHALL be: copy, move, delete and Trash, rename, new folder, attributes, archive, and other. The path text SHALL match case-insensitively as a substring of the job's first source path, its destination, or any recorded failed item's paths. Every History reply SHALL carry the number of matching jobs in each status group for the current type and path filter. Filtering SHALL NOT change ordering among matching jobs, SHALL NOT affect the unfinished (Active) view, and SHALL stay within the existing window size limit.

#### Scenario: Problems shows only jobs with failures
- **WHEN** History holds five completed jobs and two jobs with failed items, and the Problems filter is applied
- **THEN** the window holds exactly the two jobs with failures, newest finished first, with total 2

#### Scenario: Path filter matches a failed file
- **WHEN** a copy of `C:\Pictures` to `E:\Backup` failed on `IMG_4410.HEIC` and the path filter is `img_4410`
- **THEN** that job matches

#### Scenario: Status counts follow the other filters
- **WHEN** the type filter is copy and History holds three copy jobs (one with failures) and four move jobs
- **THEN** the reply counts 1 Problems, 2 Completed and 0 Cancelled

### Requirement: History retention follows the user's settings while running
The engine SHALL apply a changed history retention policy immediately, with the same protection compaction gives active work, recovered work, the undo slot and pending backups, and SHALL report how many finished jobs it removed. A dry run SHALL report how many finished jobs the policy would remove without removing them.

#### Scenario: Dry run reports without removing
- **WHEN** a policy that would remove 140 finished jobs is checked as a dry run
- **THEN** the reply says 140 and History still holds all of them
