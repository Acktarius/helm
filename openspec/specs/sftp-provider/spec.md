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

### Requirement: Transparent reconnect resumes read and write from offset
`SftpProvider` read and write handles MUST track the byte offset transferred.
When a chunk I/O fails with a reconnectable disconnect, the provider MUST
reconnect via the shared connection handle, reopen the remote file (for writes:
the existing staging path), seek to the tracked offset, and continue the
transfer without requiring Engine API changes. After successful reconnect and
resume, the completed write MUST still honour atomic publish (staging rename on
finish). `watch` MUST remain unsupported.

#### Scenario: Mid-write disconnect resumes staging
- **WHEN** a write handle has already written N bytes to staging and the session drops before finish
- **THEN** a subsequent successful write path reconnects, resumes at offset N on the same staging file, and finish publishes the full content at the destination

#### Scenario: Mid-read disconnect resumes
- **WHEN** a read handle has already returned N bytes and the session drops
- **THEN** a subsequent read continues from offset N on a reopened file after reconnect

#### Scenario: Watch still unsupported
- **WHEN** a caller invokes `watch` on `SftpProvider`
- **THEN** the call returns `Unsupported` and capabilities report `watch: false`

### Requirement: Disconnect classification for SFTP I/O
SFTP chunk and session I/O MUST distinguish reconnectable disconnect failures
from ordinary I/O and remote status errors so reconnect is attempted only for
the former.

#### Scenario: Transport disconnect is reconnectable
- **WHEN** chunk I/O fails because the SSH/SFTP session was closed by the peer
- **THEN** the failure is classified as reconnectable and reconnect-with-backoff runs before surfacing an error to the Engine

#### Scenario: Exhausted backoff fails the operation
- **WHEN** reconnect attempts are exhausted without restoring a session
- **THEN** the read or write operation returns an I/O error and does not hang indefinitely

