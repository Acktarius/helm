## ADDED Requirements

### Requirement: List latency and hang faults for deadline tests
`helm-testkit` / FakeVfs SHALL support injecting delay or hang behavior on directory `list` (or stream production) so listing-deadline tests can advance an injected clock and observe slow/timeout without real network mounts.

#### Scenario: Delayed list trips slow then timeout under TestClock
- **WHEN** FakeVfs is configured to delay `list` beyond the session slow and first-batch thresholds and the test clock advances past those thresholds
- **THEN** the listing session reports slow then fails with listing timeout as specified by listing-deadlines
