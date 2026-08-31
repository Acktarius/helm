## ADDED Requirements

### Requirement: Location-change events are invalidation-shaped

The frontend API SHALL expose `Event::LocationsChanged { generation }` for a
changed workspace discovery snapshot. The event MUST be transport-neutral,
MUST NOT invent a pane or tab, and MUST carry no candidates, errors,
credentials, paths, or mount actions. A consumer that misses the event MUST be
able to recover the current bounded state through
`Query::DiscoveredLocations`. The JSON Schema snapshot and generated desktop
types SHALL guard the additive event shape.

#### Scenario: Changed discovery emits a query address, not data
- **WHEN** continuous discovery replaces the cached candidate snapshot
- **THEN** the emitted event carries only the newest monotonic generation and the query returns the current candidates and errors

#### Scenario: Missed locations event is recoverable
- **WHEN** a consumer discards every `LocationsChanged` event and later queries discovered locations
- **THEN** the query returns the newest complete bounded snapshot

#### Scenario: Location event has no pane or candidate payload
- **WHEN** a locations-change event is serialized
- **THEN** it contains no pane, tab, candidate, error, credential, path, or mount-action field

#### Scenario: Generated contracts stay aligned
- **WHEN** API schema and frontend generation checks run
- **THEN** Rust schema, committed snapshot, and TypeScript event union contain the same `LocationsChanged` payload
