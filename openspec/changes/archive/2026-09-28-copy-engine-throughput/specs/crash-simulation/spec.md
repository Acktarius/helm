## MODIFIED Requirements

### Requirement: The engine can be killed at every checkpoint and restarted
The harness SHALL be able to terminate a running operation engine at each of a job's checkpoints in turn, without unwinding, and reopen its queue afterwards. For every such kill point the invariants SHALL be asserted: no data loss, no half-written file presented as complete, no orphan artefact, and a queue that resumes or rolls back cleanly.

This is `ARCHITECTURE.md` §8.1's crash-safety simulation, in the spirit of deterministic simulation testing: the interesting failures are not random, they are at the barriers, so every barrier is visited rather than sampled.

#### Scenario: Every checkpoint of a multi-item job is visited
- **WHEN** a job with several items is run repeatedly, killed at a different checkpoint each time, and its queue reopened
- **THEN** each run ends with every destination either complete or absent, and the resumed job reaches a correct final state

#### Scenario: A kill mid-item leaves no orphan
- **WHEN** the engine is killed while an item is mid-write and the queue is reopened
- **THEN** recovery removes the staging artefact and no leftover entry remains in the destination's parent

#### Scenario: A kill inside a parallel batch leaves no orphan and loses no completed item
- **WHEN** a job runs several items concurrently and the engine is killed after the batch's staging records are durable and after some, but not all, of the batch's items have completed, and the queue is reopened and resumed
- **THEN** every in-flight item's staging artefact is removed, no completed item is executed again, no item is skipped, and the resumed job reaches the same final state as an uninterrupted run

#### Scenario: A kill between publication and the completion record resumes cleanly under every policy
- **WHEN** the engine is killed after an item's destination is published and before its completion is recorded, serially and inside a parallel batch, and the job is resumed under each conflict policy
- **THEN** the resumed job reaches the same final state as an uninterrupted run, with no renamed duplicate, no conflict question, no extra skip and no failure caused by its own output
