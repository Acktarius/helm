# 0037. SFTP passwords via OS keychain; host keys TOFU with accept-new

- **Status**: Accepted
- **Date**: 2026-08-01
- **Area**: helm-platform / helm-vfs / remote-connect
- **Related**: openspec/changes/archive/2026-08-01-phase-5-credentials-keychain/, ADR-0034, ADR-0036

## Context

MVP trust boundaries require remote passwords in the OS keychain (never Helm
config files) and SFTP host-key TOFU with a clear accept-new / mismatch story.
Prior SFTP slices passed passwords only as transient connect args and verified
known_hosts without a learn path; unknown and changed keys both collapsed to
`HostKeyUntrusted`.

## Decision

- Own credentials behind `helm-platform::credentials::CredentialStore` with
  production `OsKeychain` (`keyring` 3.6) and `FakeCredentialStore` for tests
  (same injectable-port pattern as trash). Service `helm.sftp`; account
  `user@host:port`.
- Resolve connect passwords: explicit args/CLI/env → keychain → typed
  `CredentialMissing`. Optional `store_password` writes only after successful
  auth.
- Keep OpenSSH `known_hosts` as the trust store. `accept_new_host_key` learns
  **unknown** keys via russh `learn_known_hosts(_path)`; **changed** keys
  surface distinct `HostKeyMismatch` (with fingerprint) and are not overwritten
  by accept-new. `insecure_accept_any_host_key` remains fixture-only:
  production/release `connections.attempt.begin` and SFTP connect reject it.

## Alternatives considered

- **Call `keyring` from helm-core** — rejected: harder to mock; blurs platform
  boundary.
- **Helm-private TOFU file** — rejected: diverges from OpenSSH; dual trust
  stores.
- **Auto-TOFU without accept-new** — rejected: silent first-connect MITM;
  no prompt/CLI consent story.

## Consequences

### Positive
- Fixtures keep CLI/env passwords; production can omit password and use
  keychain; CI needs no Secret Service.
- Callers can show fingerprints for prompts; mismatch is matchable separately
  from unknown.

### Negative
- Production keychain availability still depends on the OS agent (Secret
  Service / Credential Manager / Keychain).
- Accept-new does not offer “replace changed key” in this slice.

### Neutral
- SSH key-file auth, SMB, and connection-manager UI remain deferred.

## References

- Archive: `openspec/changes/archive/2026-08-01-phase-5-credentials-keychain/`
