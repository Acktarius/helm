# platform-drives Specification

## Purpose
TBD - created by archiving change phase-2a-core-ui-state. Update Purpose after archive.
## Requirements
### Requirement: Drive enumeration lives behind portable helm-platform traits
`helm-platform` SHALL expose drive and mount enumeration behind a portable trait returning, for each entry, a mount root path, a display label, and a volume kind. All `#[cfg(target_os)]` code for this behavior MUST live in `helm-platform`; no other crate may branch on the target OS to enumerate drives.

#### Scenario: Enumeration returns the mount roots
- **WHEN** drive enumeration runs on the host
- **THEN** it returns at least one entry whose mount root exists and is listable

#### Scenario: No target-os branching outside helm-platform
- **WHEN** the workspace is checked for `cfg(target_os)` usage
- **THEN** drive enumeration branches appear only in `helm-platform`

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

