## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: Multi-mount enumeration on each OS
Native drive probes SHALL enumerate more than a single trivial root where the OS provides a mount table: Linux via `/proc/mounts` with pseudo-filesystems filtered out; macOS via the platform mount list / volumes; Windows via drive letters plus mapped or UNC network roots. Pseudo or ephemeral filesystems (e.g. proc, sysfs, tmpfs on Linux) MUST NOT appear as ordinary local locations.

#### Scenario: Linux fixture lists a real and a network mount
- **WHEN** the Linux mounts parser is fed a fixture containing an ext4 mount and an nfs mount (and proc/sysfs lines)
- **THEN** the snapshot includes the ext4 and nfs roots, classifies nfs as network, and omits proc/sysfs

#### Scenario: Windows network root is network-kind
- **WHEN** the Windows probe includes a mapped or UNC network path
- **THEN** that entry is classified as network
