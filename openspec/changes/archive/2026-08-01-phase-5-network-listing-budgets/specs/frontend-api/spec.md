## ADDED Requirements

### Requirement: Enumeration phase is observable over the API
The frontend API SHALL expose whether a tab’s enumeration is streaming, slow (waiting for first results past the slow threshold), complete, or failed (including listing timeout), so a remote frontend can show a spinner or error without in-process access to `ListingSession` internals. This MAY be fields on `WindowResult` / workspace queries and/or dedicated events, but MUST be queryable without blocking on provider I/O.

#### Scenario: Slow phase visible to a query
- **WHEN** a tab’s enumeration has entered the slow phase and a window/workspace query is issued
- **THEN** the response indicates the slow (or equivalent) enumeration state

#### Scenario: Timeout failure is visible
- **WHEN** enumeration fails due to listing timeout
- **THEN** a subsequent query reports failed/timeout rather than appearing indefinitely incomplete
