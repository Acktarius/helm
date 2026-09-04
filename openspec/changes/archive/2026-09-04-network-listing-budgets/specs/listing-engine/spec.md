## ADDED Requirements

### Requirement: Enumeration is cancellable by the caller
`ListingSession` SHALL expose an explicit cancel that stops enumeration on
demand, distinct from the cancellation already raised by dropping the session.

Cancelling SHALL move the session to a terminal cancelled phase, SHALL retain
every row that had already landed in the table, and SHALL NOT record a listing
error — a cancel is a caller decision, not a failure. Windowed queries after a
cancel SHALL return the retained rows. Cancelling an already-terminal session
(complete, failed, or cancelled) SHALL be a no-op rather than an error, so a
caller racing a completing enumeration cannot rewrite its outcome.

#### Scenario: Cancel keeps already-landed rows
- **WHEN** some batches have landed and the caller cancels the session
- **THEN** enumeration stops, the session reports the cancelled phase, and `query_window` still returns the landed rows

#### Scenario: Cancel records no listing error
- **WHEN** a session is cancelled by the caller
- **THEN** the session reports no listing error, so a consumer can distinguish a cancel from a provider failure

#### Scenario: Cancel before any batch lands
- **WHEN** a session that has produced no rows is cancelled
- **THEN** the session reports the cancelled phase with zero rows, rather than completing as an empty directory

#### Scenario: Cancelling a finished session does not rewrite its outcome
- **WHEN** an enumeration has already completed and the caller then cancels
- **THEN** the session still reports complete, and the cancel has no observable effect
