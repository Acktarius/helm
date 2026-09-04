## MODIFIED Requirements

### Requirement: List latency and hang faults for deadline tests
`helm-testkit` / FakeVfs SHALL support injecting delay or hang behavior on
directory `list` (or stream production) so listing-deadline tests can advance an
injected clock and observe the slow and stalled phases without real network
mounts.

The same latency fault SHALL be reachable from the desktop binary when it is
built with the `e2e-testing` feature, scoped to a caller-supplied path, so the
product loop can drive a genuinely stalled listing through the real application
entry points. It MUST NOT be reachable in a release build.

#### Scenario: Delayed list trips slow then stalled under TestClock
- **WHEN** FakeVfs is configured to delay `list` beyond the session indicator and stall thresholds and the test clock advances past those thresholds
- **THEN** the listing session reports slow then stalled, remains incomplete, and records no listing error, as specified by listing-deadlines

#### Scenario: Delayed list yields its rows once the delay elapses
- **WHEN** a delayed `list` finally produces entries after the stall threshold has passed
- **THEN** those entries land in the session and the session completes normally

#### Scenario: Latency fault is absent from a release build
- **WHEN** the desktop binary is built without the `e2e-testing` feature
- **THEN** no configuration can install a list-latency fault
