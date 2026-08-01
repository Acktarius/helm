# locations Specification

## Purpose
TBD - created by archiving change phase-5-locations-os-network. Update Purpose after archive.
## Requirements
### Requirement: Location model for browsable roots
`helm-core` SHALL define a `Location` as a browsable root with a stable string id, display label, kind (system, local, or network), and an absolute filesystem root path usable with the local VFS provider. Location ids MUST be derived deterministically from a normalized absolute root so the same mount yields the same id across refreshes in one process.

#### Scenario: Id stable across refresh
- **WHEN** the same mount root is present in two consecutive drive snapshots
- **THEN** the Location id for that root is identical in both `locations.list` results

#### Scenario: Kind reflects volume classification
- **WHEN** the platform marks a mount as network
- **THEN** the corresponding Location kind is network

### Requirement: Registry lists OS drives as Locations
The workspace SHALL expose a locations list built from the platform drive cache (system, local, and network OS mounts). An explicit refresh MUST re-probe the platform cache before listing. Partial platform enumeration errors MUST NOT drop successfully enumerated locations.

#### Scenario: List includes system root
- **WHEN** `locations.list` runs against a probe that returns a system root
- **THEN** the result includes a Location for that root

#### Scenario: Refresh picks up a new mount
- **WHEN** a new mount appears in the probe and locations are refreshed then listed
- **THEN** the new Location appears in the list

### Requirement: Open location navigates a pane
`locations.open` SHALL accept a location id and navigate the target pane’s active tab to that Location’s root path. An unknown id MUST return a typed error without changing the pane path. Opening MUST use the existing navigation/listing path (LocalProvider), not a special remote mode.

#### Scenario: Open moves pane to root
- **WHEN** `locations.open` runs with a known id for `/mnt/nas`
- **THEN** the target pane’s path is `/mnt/nas` (or the platform-normalized equivalent)

#### Scenario: Unknown id refuses
- **WHEN** `locations.open` runs with an id not in the current registry
- **THEN** a typed error is returned and the pane path is unchanged

