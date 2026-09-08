## MODIFIED Requirements

### Requirement: Shared connection handle with reconnect-with-backoff
Helm SHALL own a reusable SFTP connection handle (used by `SftpProvider`) that
performs reconnect-with-backoff and re-authentication when the underlying SSH
session is classified as disconnected. Ordinary remote status errors (not found,
permission, already exists) MUST NOT trigger reconnect. Exhausting the backoff schedule MUST surface a typed I/O (or equivalent) failure to the caller. The existing handle SHALL remain the sole owner of retry scheduling and expose bounded observations containing attempt ID, generation, retry stage and next retry when known. Stop retrying SHALL address that attempt, cancel its pending retry and settle affected waiters with typed outcomes. UI and job observers MUST NOT start competing retry loops. Ordinary job Cancel remains job-scoped; stopping a shared connection retry SHALL disclose all affected jobs.

#### Scenario: Reconnect after session drop
- **WHEN** the active SFTP session is dropped and a subsequent provider operation needs the session
- **THEN** the handle reconnects (within the backoff policy), re-authenticates with the same connect options, and the operation proceeds on the new session

#### Scenario: Non-disconnect errors do not reconnect
- **WHEN** a remote operation fails with a non-disconnect status (e.g. path not found)
- **THEN** the handle does not attempt reconnect and the typed error is returned

#### Scenario: Stop a shared retry
- **WHEN** two provider operations wait on one retry and the user stops its attempt ID
- **THEN** no subsequent scheduled retry starts for that attempt, both waiters settle with typed outcomes and a stale generation cannot publish success or navigation
