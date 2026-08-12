## ADDED Requirements

### Requirement: Locations expose pure cached availability
`LocationAvailability::{Available, Unavailable, Unknown}` SHALL describe only known current reachability/availability. A pure projection SHALL consume only cached drive classification, mounted-location ids, and saved `connected` state; its interface MUST accept no provider/probe, timer, or event handle. System/local and mounted SFTP Locations are Available; unprobed OS network Locations are Unknown. Unavailable is reserved for a deterministic cached unavailability fact and need not be emitted by the current no-probe projection.

#### Scenario: Cached local and mounted SFTP facts are available
- **WHEN** core projects a system/local root or mounted SFTP Location from cached state
- **THEN** it reports `Available` without I/O

#### Scenario: Unprobed network remains unknown
- **WHEN** core projects an OS network Location without a cached reachability fact
- **THEN** it reports `Unknown` and is not described as offline

#### Scenario: Pure boundary excludes status machinery
- **WHEN** the availability projection is unit tested
- **THEN** its inputs are only cached classification, mounted ids, and `connected`, so no provider/probe, timer, or event capability can be invoked

### Requirement: Saved connections correlate without conflating action state
Each saved connection SHALL retain `connected`, carry the deterministic `location_id` used by its mounted Location, and carry availability separately. Connected saved SFTP is Available; disconnected saved SFTP is Unknown, not Unavailable. Deduplication and open/connect action selection SHALL use `location_id` plus mounted/connected facts, never availability.

#### Scenario: Connected connection shares mounted identity
- **WHEN** a saved SFTP connection has a mounted Location
- **THEN** both query results carry the same `location_id`, and the mounted representation/open action wins

#### Scenario: Disconnected connection remains actionable and unknown
- **WHEN** a saved SFTP connection is disconnected and has no mounted Location
- **THEN** it reports `connected=false` and Unknown availability, and deterministic action state offers connect without calling it offline
