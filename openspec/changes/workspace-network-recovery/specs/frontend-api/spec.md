## ADDED Requirements

### Requirement: Recovery state and controls cross the shared API
The shared API SHALL expose typed Unavailable route state, provider-owned retry observations, restore outcomes and addressed recovery controls. Observation windows SHALL default to 64 and cap at 128 references, support count-only requests and reject oversized requests without unbounded allocation. Existing catalogue and listing window limits SHALL still apply to those payloads. Snapshots and events SHALL carry stable IDs and generations, omit secrets and cached file contents, and allow resynchronization after missed events. Core, CLI, desktop and TUI SHALL agree on the amended restore behavior; legacy file-only commands SHALL refuse Unavailable routes.

#### Scenario: Reconnect observer resynchronizes
- **WHEN** a client misses a retry event
- **THEN** a bounded snapshot provides its current generation and outcome without launching another retry

#### Scenario: Oversized recovery observation
- **WHEN** a client asks for more than 128 affected references
- **THEN** the API rejects the request with a typed bound error and count-only access remains available

#### Scenario: Unavailable route rejects stale file actions
- **WHEN** a client dispatches copy against an unavailable remote tab
- **THEN** core returns a typed unavailable error without resolving the stale IDs against a local listing
