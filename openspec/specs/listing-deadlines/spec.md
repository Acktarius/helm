# listing-deadlines Specification

## Purpose
TBD - created by archiving change phase-5-network-listing-budgets. Update Purpose after archive.
## Requirements
### Requirement: Listing session enforces deadline policy
`ListingSession` SHALL apply a configurable deadline policy backed by an injected `Clock`: a **slow** threshold after which a still-empty enumeration is marked slow; a **first-batch** deadline by which at least one batch MUST have landed or the session fails with a typed timeout; and a **hard** deadline after which an in-flight enumeration aborts. Default policy values SHALL align with MVP intent (slow ≈ 50 ms, first-batch ≈ 200 ms, hard deadline longer). Tests MUST prove these thresholds using the injected clock, not host wall-clock.

#### Scenario: Slow phase before first batch
- **WHEN** a provider yields no listing batches and the injected clock advances past the slow threshold
- **THEN** the session reports a slow enumeration phase (and/or emits a slow event) while still incomplete

#### Scenario: First-batch timeout fails closed
- **WHEN** no batch has landed and the injected clock advances past the first-batch deadline
- **THEN** the session ends failed with a typed listing-timeout error

#### Scenario: Hard abort keeps partial rows
- **WHEN** some batches have landed and the hard deadline elapses before completion
- **THEN** the session fails, enumeration stops, and already-landed rows remain queryable

### Requirement: Open does not block on provider list
Starting a listing session MUST return to the caller without waiting indefinitely for `VfsProvider::list` or the first stream item. The initial `list` call and stream pulls SHALL run under the session worker subject to the same deadline policy.

#### Scenario: Hung list does not stall open
- **WHEN** the provider’s `list` hangs until cancelled/timed out under the test harness
- **THEN** `ListingSession::open` (or equivalent) returns promptly with a live session handle, and the hang is observed as slow/failed on the session rather than as a blocked open call

