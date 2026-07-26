## MODIFIED Requirements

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
