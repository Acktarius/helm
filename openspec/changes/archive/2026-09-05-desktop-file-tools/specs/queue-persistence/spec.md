## ADDED Requirements

### Requirement: Deferred preparation requires a journal format transition
The journal SHALL distinguish accepted requests awaiting preparation from completed plans through a format understood by its reader. A current reader SHALL retain recovery support for valid older journals and durably record the new format before writing deferred-preparation records. Discarded torn-tail bytes SHALL be removed before appending, and a valid final record without a newline SHALL be separated from new records. Readers that do not understand this format MUST refuse it rather than treating a pending or partial plan as runnable work.

#### Scenario: Existing journal is upgraded before deferred submission
- **WHEN** a current engine opens a valid older journal and accepts an import with deferred preparation
- **THEN** the journal contains a durable format transition before the new pending request, and existing job recovery is preserved

#### Scenario: Older reader encounters deferred-capable journal
- **WHEN** an older Helm build opens the newer journal format
- **THEN** it refuses the unsupported version instead of resuming an empty or partial plan

#### Scenario: Torn older tail cannot hide the transition
- **WHEN** an older journal with a torn final record is upgraded and accepts a deferred request
- **THEN** reopening observes the format transition and accepted request rather than discarding them behind the old malformed tail
