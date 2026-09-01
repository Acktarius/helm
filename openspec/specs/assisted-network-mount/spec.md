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
`smb://host/share` URL, an exact copyable platform command, and a structured
invoke argv that matches that command. Helm MUST validate the host/share,
encode the share as one URL segment, and MUST NOT request, store, or accept
SMB credentials. Helm MAY spawn the structured argv or the platform URL
handler as specified by the Open sequence; it MUST NOT parse the copyable
command string through a shell.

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
the desktop. Preview SHALL be the default. An explicit `--open` flag SHALL run
the same Open sequence as `locations.open_smb_assist` without a pane: invoke
the URL handler with a bounded wait, refresh network Locations, and report
success only when a matching network Location is listed. Opener/GVfs errors
and a missing Location SHALL fail the process with the typed reason.

#### Scenario: CLI preview is inert and stable
- **WHEN** the operator runs `helm-cli smb-assist nas.local Public`
- **THEN** stdout contains stable OS, URL, and command lines and no process is launched

#### Scenario: CLI open succeeds only when a Location appears
- **WHEN** the operator supplies `--open` for a valid plan and a matching network Location is listed after the bounded wait
- **THEN** the command exits 0 and names that Location

#### Scenario: CLI open reports opener failure
- **WHEN** the operator supplies `--open` and the URL opener fails within the wait bound
- **THEN** the process exits non-zero with the opener reason and does not print a success line

### Requirement: Open sequence navigates a matching network Location

`locations.open_smb_assist` SHALL accept host, share, and an optional target
pane. If a network Location already correlates to that host/share, it SHALL
open that Location in the pane when provided and MUST NOT spawn an opener.
Otherwise it SHALL invoke the URL handler with the bounded wait, refresh OS
network Locations, and open a newly correlated Location in the pane when
provided. A typed opener error or a missing Location after the wait SHALL
leave the pane unchanged.

#### Scenario: Already-mounted share opens the pane without spawning
- **WHEN** a network Location whose label or root matches the host/share is already listed and the command includes a pane
- **THEN** that Location is opened in the pane and no URL opener is spawned

#### Scenario: Successful handoff opens the pane
- **WHEN** the URL handler starts without error and a matching network Location is listed after refresh
- **THEN** the command opens that Location in the supplied pane

#### Scenario: Missing Location is a typed failure
- **WHEN** the URL handler reports no error and no matching network Location is listed after the wait
- **THEN** the command fails with a typed share-did-not-appear error and the pane path is unchanged

### Requirement: Startup remount uses planner argv

When auto-reconnect runs for a saved SMB connection, Helm SHALL spawn the
plan's structured mount argv (Linux: `gio mount` plus the canonical URL) with
no credentials, wait the same bound, and treat a matching network Location as
success. Failures SHALL be collected in the existing secret-free auto-reconnect
report. This path MUST NOT open a pane.

#### Scenario: Flagged SMB records a mount argv invoke
- **WHEN** workspace open auto-reconnects a saved SMB entry with `auto_reconnect = true`
- **THEN** the mount argv is invoked for that plan URL and a matching Location, if listed, is registered as a success nickname

