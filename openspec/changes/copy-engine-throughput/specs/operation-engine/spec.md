## MODIFIED Requirements

### Requirement: Progress is reported per job and in aggregate
A job SHALL report items completed against items total and bytes transferred against bytes total, and the queue SHALL report an aggregate across running jobs.

Progress SHALL be emitted deterministically — on item completion and on crossing byte thresholds — not on a timer. Emission that depends on how fast the machine is produces tests that assert nothing.

A job SHALL NOT emit more than one progress notification per 50 ms of the engine's clock; notifications arriving faster are coalesced into the next one, and a coalesced notification is never lost — the last state is always emitted. Changes of job state and terminal outcomes SHALL be emitted immediately, never coalesced away. Because the limit is measured on the engine's clock, a stepped test clock keeps emission reproducible.

#### Scenario: Item and byte progress both advance
- **WHEN** a job copying several files of known size runs to completion
- **THEN** its reported item count and byte count reach exactly the totals from its plan

#### Scenario: Emission is reproducible
- **WHEN** the same job runs twice against the same in-memory fixture with a parallel width of one and the same stepped engine clock
- **THEN** the same sequence of progress emissions is produced both times

#### Scenario: Emission rate is bounded without losing the final state
- **WHEN** a job completes hundreds of items within one 50 ms interval of the engine clock
- **THEN** at most one progress notification covers that interval, the terminal outcome is emitted immediately, and the last emitted progress equals the job's final counts

## ADDED Requirements

### Requirement: Small independent items run in parallel within a job
A job SHALL execute consecutive independent small items concurrently, up to the parallel width its provider reports for the item's source and destination. Independent small items are file copies of known size no larger than 16 MiB whose destination directory already exists or was created by an earlier completed item, and file deletes. Every other item — directory creation or removal, rename or move, pack, and a copy whose destination was known to be occupied when the job was planned (and so may need an overwrite backup) — SHALL run alone, after every earlier item has completed and before any later item starts. With a width of one, execution SHALL be exactly sequential.

When an item parks for a conflict decision, fails under a stop-on-error policy, or the job is paused or cancelled, the job SHALL start no further item; items already running complete or observe the interruption within the bounded delay the pause requirement sets. Undo receipt effects SHALL be ordered by item index regardless of completion order.

#### Scenario: A parallel copy produces the serial result
- **WHEN** a job copies a directory of many small files with a parallel width above one
- **THEN** the destination tree, the job's item and byte totals, its per-item outcomes and its undo receipt are the same as with a width of one

#### Scenario: A directory is created before anything runs inside it
- **WHEN** a parallel copy includes a subdirectory and the files inside it
- **THEN** no file inside the subdirectory starts before the subdirectory's creation item has completed

#### Scenario: A directory is removed only after its contents
- **WHEN** a parallel delete removes a directory and its files
- **THEN** the directory's removal starts only after every file inside it has been removed

#### Scenario: Pause stops dispatching mid-batch
- **WHEN** a job is paused while several items are running
- **THEN** no further item starts, the running items complete or are interrupted, and resuming continues with the lowest-indexed item not completed

#### Scenario: A stop-on-error failure starts nothing new
- **WHEN** an item fails under a stop-on-error policy while other items of its batch are running
- **THEN** no further item starts and the job ends failed once the running items have settled

#### Scenario: Undo of a parallel copy reverses leaf-first
- **WHEN** a parallel copy that created a tree is undone
- **THEN** the reversal removes every file before the directory that contains it

#### Scenario: A publish-time overwrite inside a batch replaces only its own item
- **WHEN** a parallel copy under the Overwrite policy reaches an item whose destination became occupied after planning while other items of its batch are running
- **THEN** that item's backup is taken and its new content published, every other item completes normally, and the undo receipt restores the occupant for that item only

### Requirement: A destination occupied at publication follows the conflict policy
When an item's destination was free when the job was planned but is occupied when the item publishes, the engine SHALL apply the job's conflict policy at that moment — failing, skipping, parking for a decision, or replacing — exactly as it would have for a collision found at planning time, and SHALL NOT replace the occupant unless the policy says so.

#### Scenario: A file created during the job is not overwritten under Fail
- **WHEN** a copy under the Fail policy reaches an item whose destination another process created after planning
- **THEN** the item fails naming the collision and the other process's file is unchanged

#### Scenario: A publish-time collision under Ask parks the job
- **WHEN** a copy under the Ask policy reaches an item whose destination became occupied after planning
- **THEN** the job parks on that item with the conflict details, and resolving it with Overwrite publishes the new content in place of the occupant
