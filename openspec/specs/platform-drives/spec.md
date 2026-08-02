# platform-drives Specification

## Purpose
TBD - created by archiving change phase-2a-core-ui-state. Update Purpose after archive.
## Requirements
### Requirement: Drive enumeration lives behind portable helm-platform traits
`helm-platform` SHALL expose drive and mount enumeration behind a portable trait returning, for each entry, a mount root path, a display label, and a volume kind. Volume kind SHALL distinguish at least **system**, **local**, and **network** OS mounts. All `#[cfg(target_os)]` code for this behavior MUST live in `helm-platform`; no other crate may branch on the target OS to enumerate drives.

#### Scenario: Enumeration returns the mount roots
- **WHEN** drive enumeration runs on the host
- **THEN** it returns at least one entry whose mount root exists and is listable

#### Scenario: No target-os branching outside helm-platform
- **WHEN** the workspace is checked for `cfg(target_os)` usage
- **THEN** drive enumeration branches appear only in `helm-platform`

#### Scenario: Network mounts are classified
- **WHEN** the OS exposes a network filesystem mount (e.g. NFS/CIFS on Linux, mapped/UNC on Windows) that the probe includes
- **THEN** that entry’s volume kind is network

### Requirement: Enumeration results are cached and explicitly refreshable
Drive enumeration SHALL be cached rather than recomputed per call, and SHALL expose an explicit refresh. This replaces the current behavior where the Windows path probes `A:` through `Z:` with a filesystem existence check on **every** call, which is a performance defect on the drive-menu path.

#### Scenario: Repeated reads do not re-probe
- **WHEN** drive enumeration is read repeatedly without an explicit refresh
- **THEN** the underlying per-drive probing runs once, not once per read

#### Scenario: Refresh observes a change
- **WHEN** the drive set changes and an explicit refresh is requested
- **THEN** the newly available mount root appears in the enumeration

### Requirement: Enumeration failures degrade rather than panic
A failure to enumerate a single drive or mount MUST NOT panic and MUST NOT discard the entries that did enumerate successfully.

#### Scenario: One unreadable drive does not lose the rest
- **WHEN** one candidate mount cannot be queried
- **THEN** enumeration returns the remaining entries and reports the failure as a typed error rather than panicking

### Requirement: Multi-mount enumeration on each OS
Native drive probes SHALL enumerate more than a single trivial root where the OS provides a mount table: Linux via `/proc/mounts` with pseudo-filesystems filtered out; macOS via the platform mount list / volumes; Windows via drive letters plus mapped or UNC network roots. Pseudo or ephemeral filesystems (e.g. proc, sysfs, tmpfs on Linux) MUST NOT appear as ordinary local locations.

#### Scenario: Linux fixture lists a real and a network mount
- **WHEN** the Linux mounts parser is fed a fixture containing an ext4 mount and an nfs mount (and proc/sysfs lines)
- **THEN** the snapshot includes the ext4 and nfs roots, classifies nfs as network, and omits proc/sysfs

#### Scenario: Windows network root is network-kind
- **WHEN** the Windows probe includes a mapped or UNC network path
- **THEN** that entry is classified as network

### Requirement: CLI can filter enumerated drives by kind
`helm-cli drives` SHALL accept an optional `--kind` filter
(`system` | `local` | `network`) that prints only matching entries. An
optional `--require-network` flag SHALL exit non-zero when no network entries
remain after filtering (implies network filter when used alone).

#### Scenario: Kind filter narrows output
- **WHEN** `helm-cli drives --kind network` runs against a probe that has
  system, local, and network roots
- **THEN** only network roots appear on stdout

#### Scenario: Require-network fails closed when empty
- **WHEN** `--require-network` is set and no network volumes are present
- **THEN** exit status is non-zero and stderr explains that no network mounts
  were found
