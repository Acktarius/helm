# 0036. SFTP reconnect is provider-transparent offset resume

- **Status**: Accepted
- **Date**: 2026-08-01
- **Area**: helm-vfs
- **Related**: openspec/changes/archive/2026-08-01-phase-5-remote-reconnect/, ADR-0034, ADR-0035

## Context

SFTP sessions drop mid-transfer. ADR-0035 deferred reconnect/resume. The Engine
has no mid-file byte checkpoint; MVP still needs mid-copy survival.

## Decision

- Own reconnect in an `SftpConnection` handle (backoff + re-auth) used by
  `SftpProvider`.
- On reconnectable I/O failure, read/write handles reopen/seek to tracked
  `offset` and continue the same call — **no Engine API change**.
- Auth/NotFound-style errors must not trigger reconnect.
- Fixture servers expose `disconnect_clients()` for deterministic proofs.

## Alternatives considered

- **Engine-aware Disconnected pause** — rejected for this slice (larger API).
- **Whole-item retry only** — rejected: misses offset resume MVP intent.

## Consequences

### Positive
- Ordinary `file.copy` survives mid-transfer disconnect with matching bytes.
- Shape reusable later for other remotes (policy knobs).

### Negative
- Single-session mutex during reconnect; pool fan-out deferred.
- Host-key/password paths unchanged (keychain still deferred).

## References

- Archive: `openspec/changes/archive/2026-08-01-phase-5-remote-reconnect/`
