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

### Requirement: SMB assistance prepares an OS-owned mount handoff

Helm SHALL accept an explicit SMB host and share name and produce a bounded,
non-secret assistance plan containing the current OS, a canonical
`smb://host/share` URL, and an exact platform-specific command suitable for
copying. Helm MUST validate the host/share, encode the share as one URL segment,
and MUST NOT invoke a mount tool, request credentials, store credentials, or
claim the share mounted.

#### Scenario: Valid host and share produce one canonical plan
- **WHEN** assistance is requested for host `nas.local` and share `Team Files`
- **THEN** the plan contains `smb://nas.local/Team%20Files` and the current platform's exact copyable command

#### Scenario: Invalid endpoint is refused before launch
- **WHEN** the host or share is empty, contains controls, or would escape its URL component
- **THEN** Helm returns a typed validation error and invokes no opener or mount process

#### Scenario: Plan contains no credential channel
- **WHEN** an assistance plan crosses the API or CLI boundary
- **THEN** its schema contains only OS, URL, and command fields and no username, password, secret, or credential field

### Requirement: Headless SMB assistance uses the product planner

`helm-cli` SHALL expose a preview command using the same assistance planner as
the desktop. Preview SHALL be the default; an explicit `--open` flag SHALL hand
the validated URL to the system opener and SHALL report only successful launch,
not a successful mount.

#### Scenario: CLI preview is inert and stable
- **WHEN** the operator runs `helm-cli smb-assist nas.local Public`
- **THEN** stdout contains stable OS, URL, and command lines and no process is launched

#### Scenario: CLI open uses the validated URL
- **WHEN** the operator supplies `--open` for a valid plan
- **THEN** the system opener receives that plan's canonical URL as one argument and the CLI does not invoke a mount executable
