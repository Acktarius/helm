## ADDED Requirements

### Requirement: Resume bounded inventory across runs

Developer Storage SHALL persist inventory progress locally across worker exits and restarts, bounded across discovery, nested sizing and verification. It SHALL advance fairly across approved folders, continue large directories and revisit changed or stale areas without repeating a full discovery on each check. It SHALL distinguish known bytes, pending work, stale results and inaccessible paths. It SHALL reject obsolete checkpoints on changed scope or identity, recover safely from corrupt state and avoid double counting. Saved inventory SHALL NOT authorize removal.

#### Scenario: Large tree and small sibling
- **WHEN** the first root exceeds 500,000 entries, one directory exceeds a slice and a second root has one candidate
- **THEN** successive bounded checks advance beyond the first slice and visit the second root before finishing the first
- **AND** after restart a stable tree converges without recounting aliases or reporting pending bytes as zero

#### Scenario: Busy or unreachable subtree
- **WHEN** one subtree changes repeatedly or stays inaccessible while others are stable
- **THEN** Helm shows affected paths and reasons, limits retries and continues work elsewhere
- **AND** subsequent healthy checks reuse current results without a full walk

#### Scenario: Removed scope and replaced candidate
- **WHEN** a folder is removed from monitoring or a candidate is replaced between inventory and recovery
- **THEN** Helm drops obsolete work and requires fresh scope, identity and eligibility checks before deletion

#### Scenario: Recovery from a damaged inventory
- **WHEN** saved progress is unreadable or cancellation interrupts a slice
- **THEN** Helm resumes from valid state or rebuilds affected inventory in bounded steps without losing settings, replaying deletion or blocking drive checks
