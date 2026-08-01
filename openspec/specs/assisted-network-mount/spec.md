# assisted-network-mount Specification

## Purpose
MVP NAS browsing via OS-mounted SMB/NFS as Network Locations (assisted mount; no in-app SMB / no GPL in default build).

## Requirements
### Requirement: Assisted OS mount is the MVP NAS path
Helm SHALL treat OS-mounted SMB/NFS (and platform-equivalent network volumes)
as the Phase 5 Tier 3 MVP way to browse a NAS: users mount with the OS; Helm
enumerates those mounts as Locations with kind **network** and opens them
through the local VFS provider. The default product build MUST NOT depend on
libsmbclient or other GPL-linked SMB libraries, and MUST NOT ship an in-app
SMB wire-protocol provider until a separate change records a pure-Rust
viability decision.

#### Scenario: Network Location opens via local provider
- **WHEN** the platform enumerates an OS network mount (e.g. cifs/nfs/smbfs or
  mapped/UNC) and the operator opens that Location
- **THEN** the pane navigates to that root and listing is served by the local
  provider (not an in-app SMB client)

#### Scenario: Default build stays free of GPL SMB deps
- **WHEN** Helm is built with default features
- **THEN** the dependency graph does not include libsmbclient bindings or
  other GPL-linked SMB client crates for product code

### Requirement: Operator can verify network mounts are visible
`helm-cli` SHALL provide a way to list only network-classified drive entries
and optionally fail when none are present, so operators can confirm an
assisted mount is visible to Helm without opening a full workspace session.

#### Scenario: Filter drives to network kind
- **WHEN** the operator runs `helm-cli drives --kind network`
- **THEN** only entries whose volume kind is network are printed (one root
  path per line)

#### Scenario: Require at least one network mount
- **WHEN** the operator runs `helm-cli drives --kind network --require-network`
  and the probe returns zero network entries
- **THEN** the process exits non-zero with an actionable error on stderr

#### Scenario: Fixture-backed network location product loop
- **WHEN** the assisted-network e2e script runs against a drives fixture that
  includes a network root with a marker file
- **THEN** `query locations` shows that network Location and `locations.open`
  followed by `query window` shows the marker (CI needs no real NAS)
