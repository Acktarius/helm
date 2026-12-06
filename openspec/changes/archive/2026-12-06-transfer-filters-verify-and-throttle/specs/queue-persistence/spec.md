## ADDED Requirements

### Requirement: Transfer options are journaled with the job
The journal SHALL record a job's transfer options (filter, verify, speed limit) with its accepted request. It SHALL record each later per-job speed-limit change, and the last recorded value wins on recovery. It SHALL record the filter outcome counts with the plan. These records SHALL use the journal's format-transition mechanism: a current reader SHALL recover older journals with default options, and readers that do not understand the new format MUST refuse it rather than resume filtered, verified or limited work without those guarantees. Recovery SHALL resume the journaled plan without rescanning. A recovered import whose preparation had not completed SHALL apply its recorded filter when it is prepared.

#### Scenario: A recovered job keeps its options
- **WHEN** a verified copy limited to 1 MiB/s, whose limit was later changed to 2 MiB/s, is interrupted and reopened
- **THEN** the recovered job reports `verify = true` and a 2 MiB/s limit, and after `ResumeRecovered` its remaining items are verified and limited

#### Scenario: Older journal recovers with defaults
- **WHEN** a journal written before transfer options existed is reopened by the current reader
- **THEN** its jobs recover exactly as before, with no filter, no verification and no per-job limit

#### Scenario: Older reader refuses the new format
- **WHEN** an older Helm build opens a journal holding transfer options
- **THEN** it refuses the unsupported format instead of running the work without them

### Requirement: Interrupted verification leaves nothing published
A process killed while an item is being written or read back for verification SHALL leave that item's destination exactly as before the item. Recovery SHALL discard its staging artefact by the recorded tag and redo the item in full, including verification. An item found published before the kill but not recorded complete SHALL be recognised as verified, because publication of a verified item happens only after a matching check.

#### Scenario: Kill during read-back
- **WHEN** the process is killed while a verified item is being read back, and the queue is reopened and resumed
- **THEN** no staging artefact remains, the destination was absent or unchanged until the redo, and the redone item is verified before publication
