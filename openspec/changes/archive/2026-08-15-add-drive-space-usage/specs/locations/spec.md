## MODIFIED Requirements

### Requirement: Location model for browsable roots
`helm-core` SHALL define a `Location` as a browsable root with a stable string id, display label, kind (**system, local, network, or remote**), a root path usable with the VFS mount table, and optional raw total and available byte counts. For OS mounts the root remains an absolute filesystem path for LocalProvider and capacity is copied from the cached platform drive entry. For connected remotes the root identifies the mounted remote Location (opaque/stable id path) served by the remote provider and capacity remains unknown. Location ids MUST be derived deterministically so the same OS mount or same remote connection identity yields the same id across refreshes in one process.

#### Scenario: Id stable across refresh
- **WHEN** the same mount root is present in two consecutive drive snapshots
- **THEN** the Location id for that root is identical in both `locations.list` results

#### Scenario: Kind reflects volume classification
- **WHEN** the platform marks a mount as network
- **THEN** the corresponding Location kind is network

#### Scenario: OS capacity survives mapping
- **WHEN** a platform drive entry has total and available bytes
- **THEN** the corresponding Location has the same raw values

#### Scenario: Connected SFTP is remote kind with unknown capacity
- **WHEN** an SFTP connection is registered as a Location
- **THEN** its kind is remote and both capacity values are absent
