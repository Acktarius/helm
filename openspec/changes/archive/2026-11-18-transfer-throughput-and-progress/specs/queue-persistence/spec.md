## ADDED Requirements

### Requirement: Non-mutating skip checkpoints can be batched durably
The journal SHALL preserve individual skipped item identities while allowing bounded groups to share a durable write. Settled batch progress SHALL NOT be published before its checkpoint succeeds. Existing starting-before-mutation and publication/recovery guarantees SHALL remain intact. Recoverable skipped-byte facts SHALL derive from retained plans and outcomes; unavailable retired legacy facts SHALL remain unknown.

#### Scenario: Restart after a committed skip batch
- **WHEN** the engine restarts after a skip batch checkpoint
- **THEN** those exact items remain skipped and known skipped-byte work is reconstructed without executing them

#### Scenario: A checkpoint fails
- **WHEN** writing or syncing a skip batch fails
- **THEN** execution stops with a journal error instead of reporting the uncommitted batch as complete

#### Scenario: A torn non-mutating tail
- **WHEN** a crash interrupts a batch record tail
- **THEN** complete preceding item records replay and any unrecorded skip is safely rechecked without fabricating a mutation
