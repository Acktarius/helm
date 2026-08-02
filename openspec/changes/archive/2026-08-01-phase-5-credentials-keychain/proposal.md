## Why

SFTP connect still requires plaintext passwords on every `locations.connect` and
only verifies host keys against `known_hosts` without a learn/accept-new path.
MVP-PLAN trust boundaries require OS keychain storage (never Helm config files)
and TOFU with a clear fingerprint / accept-new story before remote feels safe
for daily use.

## What Changes

- Add a portable **credential store** in `helm-platform` (`keyring` + fake
  in-memory backend for tests): get/set/delete SFTP passwords by
  `user@host:port`.
- Wire `locations.connect` / `helm-cli` to **prefer keychain** when password is
  omitted; keep env/CLI password for fixtures; optional `store_password` after
  successful auth.
- Host-key **TOFU**: unknown key can be recorded via `accept_new_host_key`
  (OpenSSH known_hosts / russh learn); **changed** key refuses with typed
  `HostKeyMismatch` (fingerprint included); insecure accept-any remains
  fixture-only.
- Tests without live Secret Service; e2e where feasible; docs + MVP-PLAN.
- **Out of scope:** SMB, mDNS, connection-manager UI, SSH key-file auth,
  connection pooling.

## Capabilities

### New Capabilities

- `credentials-keychain`: OS keychain port for remote passwords; never persist
  secrets in Helm-owned config files; fake store for CI.

### Modified Capabilities

- `remote-connect`: connect resolves password from args then keychain; optional
  store-on-success; accept-new host-key policy and typed mismatch/untrusted
  errors with fingerprints.
- `sftp-provider`: host-key verify/learn path and mismatch classification on
  the shared connection handle (password still Debug-redacted).

## Impact

- **Crates:** `helm-platform` (new `credentials` module + `keyring` dep),
  `helm-vfs` (host-key errors / learn), `helm-core` (connect args + resolution),
  `helm-cli` (flags/env merge), docs / MVP-PLAN / tech-stack.
- **Deps:** `keyring` (workspace); existing `russh` learn/check APIs.
- **ADR:** expected at archive (credential port + OpenSSH TOFU / accept-new).

## Decision record

- ADR: [`docs/adr/0037-sftp-credentials-keychain-host-key-tofu.md`](../../../../docs/adr/0037-sftp-credentials-keychain-host-key-tofu.md)
