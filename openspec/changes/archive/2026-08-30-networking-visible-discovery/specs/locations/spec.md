## MODIFIED Requirements

### Requirement: Locations expose pure cached availability
`LocationAvailability::{Available, Unavailable, Unknown}` SHALL describe only known
current reachability/availability. A pure projection SHALL consume only cached drive
inspection/classification, mounted-location ids, and saved `connected` state; its
interface MUST accept no provider/probe, timer, or event handle. System/local and
mounted SFTP Locations are Available. A network Location with a successful cached
inspection is Available, a deterministic cached access failure is Unavailable, and an
inconclusive or absent reachability fact is Unknown.

#### Scenario: Cached local and mounted SFTP facts are available
- **WHEN** core projects a system/local root or mounted SFTP Location from cached state
- **THEN** it reports `Available` without I/O

#### Scenario: Reachable network is available
- **WHEN** core projects an OS network Location with a successful cached inspection fact
- **THEN** it reports `Available` without probing the root again

#### Scenario: Deterministically unreachable network is unavailable
- **WHEN** core projects an OS network Location with a cached access-failure fact
- **THEN** it reports `Unavailable` while retaining the Location row

#### Scenario: Inconclusive network remains unknown
- **WHEN** core projects an OS network Location without a conclusive cached reachability fact
- **THEN** it reports `Unknown` and is not described as offline

#### Scenario: Pure boundary excludes status machinery
- **WHEN** the availability projection is unit tested
- **THEN** its inputs are only cached classification, mounted ids, `connected`, and cached reachability, so no provider/probe, timer, or event capability can be invoked

## ADDED Requirements

### Requirement: Mounted SFTP Locations retain human connection identity
A direct SFTP connection SHALL register a remote Location labelled by core-owned server
identity. Connecting a saved entry, including auto-reconnect, SHALL register the same
deterministic Location id/root but replace its visible label with the saved nickname.
Provider identity SHALL refine SFTP paths from the longest matching mounted remote
Location and SHALL NOT look up or compose labels in a frontend.

#### Scenario: Saved connection nickname becomes mounted label
- **WHEN** saved connection `work-box` connects successfully
- **THEN** its mounted remote Location keeps the deterministic SFTP id/root and uses `work-box` as its label

#### Scenario: Direct connection has server fallback
- **WHEN** a direct SFTP connection succeeds without a saved nickname
- **THEN** its mounted Location label identifies `user@host` and includes the port only when it is non-default

#### Scenario: Nested remote path keeps mount identity
- **WHEN** pane chrome is queried below a mounted SFTP root
- **THEN** longest-prefix refinement returns that remote Location label without probing or reading credentials
