# vfs-provider Specification

## Purpose
TBD - created by archiving change phase-0-bedrock. Update Purpose after archive.
## Requirements
### Requirement: VPath round-trip
`VPath` segments SHALL be `VfsName`s (OS-string backed). `VPath` MUST satisfy `parse(display(p)) == p` for all paths whose segments are valid UTF-8, and MUST support constructing paths with non-UTF-8 segments via `VPath::from_os_path` and `push`, preserving the exact OS bytes for provider operations.

#### Scenario: Property holds
- **WHEN** property tests generate valid UTF-8 `VPath` values
- **THEN** parsing the displayed form yields an equal path

#### Scenario: Non-UTF-8 segment preserved
- **WHEN** a `VPath` is built via `from_os_path` from an OS path containing a non-UTF-8 segment
- **THEN** the segment's exact `OsStr` is recoverable from the path and display is lossy UTF-8

### Requirement: Full VfsProvider method set
`VfsProvider` SHALL declare the ARCHITECTURE §5.2 method set (`list`, `metadata`, `read`, `write`, `mkdir`, `delete`, `rename`, `watch`, `capabilities`). The trait SHALL remain synchronous and object-safe; `DirEntry.name` SHALL be a `VfsName`.

The write-side methods SHALL carry **normative semantics** on the trait — atomic publish, overwrite behaviour, and error taxonomy — rather than existing only as signatures that default to `Unsupported`. Two providers implementing the same signature to different semantics is indistinguishable from a correct implementation until it corrupts data, so the contract lives with the declaration and is verified by the shared conformance suite (see the `vfs-write` capability).

`Capabilities` flags SHALL be obligations rather than hints: a flag reported true means the operation is implemented and honours the documented contract.

#### Scenario: Unsupported ops are typed errors
- **WHEN** a caller invokes a method the provider does not implement
- **THEN** the call returns `VfsError::Unsupported { op }` and MUST NOT panic

#### Scenario: A true capability flag implies contract compliance
- **WHEN** a provider reports a write-side capability as true
- **THEN** that operation passes the shared conformance suite for that provider

#### Scenario: Write-side semantics are documented with the trait
- **WHEN** an implementer reads the trait
- **THEN** each write-side method states its atomicity, its behaviour when the target exists, and which typed errors it returns — sufficient to implement a new provider without reading an existing one

### Requirement: VfsName exact round-trip with lossy display
`helm-vfs` SHALL provide a `VfsName` type wrapping the platform-native name (`OsString`) with total ordering, exact `as_os_str()` round-trip for operations, and a cached-free `display()` producing lossy UTF-8 for presentation.

#### Scenario: Exact bytes preserved
- **WHEN** a `VfsName` is created from a non-UTF-8 `OsStr`
- **THEN** `as_os_str()` returns the identical value and `display()` returns a lossy UTF-8 string

### Requirement: MountTable prefix resolution
`helm-vfs` SHALL provide a `MountTable` that resolves a `VPath` to `(provider, provider-relative VPath)` by longest mount-point prefix. Resolution of a path with no matching mount MUST return a typed error, not panic. The platform-local mount set SHALL be built from `helm-platform` drive enumeration rather than probed by `MountTable` itself, and MUST NOT perform filesystem probing on each resolution call.

#### Scenario: Longest prefix wins
- **WHEN** mounts exist at `/` and `/mnt/zip` and `/mnt/zip/photos/a.jpg` is resolved
- **THEN** the `/mnt/zip` provider is selected with relative path `/photos/a.jpg`

#### Scenario: Root mount resolves everything
- **WHEN** only a root mount is registered
- **THEN** any absolute `VPath` resolves to that provider with the full path as relative

#### Scenario: Mount set comes from helm-platform
- **WHEN** the platform-local mount table is constructed
- **THEN** its mount roots are those reported by `helm-platform` drive enumeration

#### Scenario: Resolution does not probe the filesystem
- **WHEN** many paths are resolved in succession against the platform-local mount table
- **THEN** no per-resolution filesystem existence probing of candidate drive roots occurs

### Requirement: Metadata carries file type and hidden flag
`Metadata` SHALL expose a `FileType` distinguishing `File`, `Dir`, and `Symlink` (with optional target kind, representing broken links), plus `size`, `mtime`, and `is_hidden`.

#### Scenario: Symlink type representable
- **WHEN** a provider yields a symlink entry whose target is missing
- **THEN** the metadata's file type is `Symlink` with no target kind

### Requirement: Channel-backed cancellable WatchStream
`WatchStream` SHALL be backed by a channel supporting blocking `recv` and non-blocking `try_recv`, and SHALL carry a cancellation guard whose drop terminates the stream. Debouncing MUST NOT be performed by providers.

#### Scenario: try_recv on empty stream
- **WHEN** `try_recv` is called with no pending events
- **THEN** it returns without blocking and the stream remains usable

