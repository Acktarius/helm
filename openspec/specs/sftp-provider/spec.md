# sftp-provider Specification

## Purpose
TBD - created by archiving change phase-5-sftp-provider. Update Purpose after archive.
## Requirements
### Requirement: SFTP provider implements browse VFS surface
`helm-vfs` SHALL provide an `SftpProvider` implementing `VfsProvider` over SFTP
(`russh` / `russh-sftp`). It MUST support `list`, `metadata`, `read`, `write`,
`mkdir`, `delete`, and `rename` against the connected remote. `watch` MUST be
reported false and `watch` calls MUST return `Unsupported`. When the provider
stages then renames into place, `atomic_publish` MUST be true; otherwise it MUST
be false and incomplete writes MUST NOT leave a complete file at the final name
on successful abandon semantics defined by `vfs-write`.

#### Scenario: List remote directory
- **WHEN** a connected `SftpProvider` lists a remote directory that contains files
- **THEN** the listing stream yields those entries with names and types

#### Scenario: Watch unsupported
- **WHEN** a caller invokes `watch` on `SftpProvider`
- **THEN** the call returns `Unsupported` and capabilities report `watch: false`

#### Scenario: Write creates remote content
- **WHEN** a caller writes bytes through `SftpProvider::write` and completes the handle
- **THEN** a subsequent `read` of that path yields those bytes

#### Scenario: Mkdir on remote
- **WHEN** a caller invokes `mkdir` on a non-existent remote path whose parent exists
- **THEN** the directory exists and a second `mkdir` on the same path fails

### Requirement: Sync API over async transport
`SftpProvider` SHALL expose the synchronous `VfsProvider` trait. Async SFTP I/O MUST
be driven inside the provider (e.g. dedicated runtime) so callers and
`ListingSession` remain unchanged.

#### Scenario: Open listing does not require async caller
- **WHEN** `ListingSession::open` uses an `SftpProvider` as the mount provider
- **THEN** listing proceeds through the existing sync session path

### Requirement: SFTP write-side operations map remote errors
`SftpProvider` write-side methods MUST map remote failures into typed
`VfsError` variants (NotFound, AlreadyExists, PermissionDenied, NotADirectory,
IsADirectory, Io, Unsupported) rather than panicking or returning opaque strings
only.

#### Scenario: Delete missing path
- **WHEN** `delete` targets a path that does not exist on the remote
- **THEN** the call returns `NotFound` (or the provider's documented equivalent
  typed error) without panicking

