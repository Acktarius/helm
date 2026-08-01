# sftp-provider Specification

## Purpose
TBD - created by archiving change phase-5-sftp-provider. Update Purpose after archive.
## Requirements
### Requirement: SFTP provider implements browse VFS surface
`helm-vfs` SHALL provide an `SftpProvider` implementing `VfsProvider` over SFTP
(`russh` / `russh-sftp`). It MUST support `list`, `metadata`, and `read` against the
connected remote. `watch` MUST be reported false. Write-side operations
(`write`, `mkdir`, `delete`, `rename`) MUST return `VfsError::Unsupported` in this
capability slice unless a later change expands capabilities.

#### Scenario: List remote directory
- **WHEN** a connected `SftpProvider` lists a remote directory that contains files
- **THEN** the listing stream yields those entries with names and types

#### Scenario: Watch unsupported
- **WHEN** a caller invokes `watch` on `SftpProvider`
- **THEN** the call returns `Unsupported` and capabilities report `watch: false`

#### Scenario: Write unsupported in browse slice
- **WHEN** a caller invokes `mkdir` on `SftpProvider` before write capabilities ship
- **THEN** the call returns `Unsupported` without mutating the remote

### Requirement: Sync API over async transport
`SftpProvider` SHALL expose the synchronous `VfsProvider` trait. Async SFTP I/O MUST
be driven inside the provider (e.g. dedicated runtime) so callers and
`ListingSession` remain unchanged.

#### Scenario: Open listing does not require async caller
- **WHEN** `ListingSession::open` uses an `SftpProvider` as the mount provider
- **THEN** listing proceeds through the existing sync session path

