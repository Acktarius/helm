## ADDED Requirements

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
