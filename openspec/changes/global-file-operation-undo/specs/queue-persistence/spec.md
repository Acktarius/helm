## ADDED Requirements

### Requirement: Undo state and artifacts survive restart
The durable queue journal SHALL reconstruct the global undo descriptor,
receipt effects, spent state, and every still-owned backup tag. A journal from
before global undo existed SHALL recover normally with an empty undo slot;
completed legacy jobs MUST NOT be guessed into receipts.

#### Scenario: Ready undo survives restart
- **WHEN** a reversible job completes, the process exits, and the same queue reopens
- **THEN** the same operation and source job are reported ready for undo

#### Scenario: Legacy journal has no invented undo
- **WHEN** a current engine opens a valid older journal containing completed jobs but no undo records
- **THEN** those jobs recover and global undo reports an empty slot

### Requirement: Backup cleanup is exact and journaled
Replacing or spending the single slot SHALL schedule cleanup of obsolete
journal-owned backup artifacts by exact recorded tag. Recovery MUST retry
recorded incomplete cleanup and MUST NOT glob for or delete lookalike user
paths.

#### Scenario: New slot cleans the old backup
- **WHEN** a newer completed action replaces a slot that owns an overwrite backup
- **THEN** the old backup is deleted through recorded cleanup and no longer counts as recoverable state

#### Scenario: Cleanup failure remains visible
- **WHEN** a provider refuses backup cleanup
- **THEN** recovery retains the exact cleanup record and reports the storage error without deleting unrelated entries
