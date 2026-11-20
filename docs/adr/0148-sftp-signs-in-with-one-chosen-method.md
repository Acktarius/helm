# 0148. SFTP signs in with one chosen method: password, key file or agent

- **Status**: Accepted
- **Date**: 2026-11-20
- **Area**: helm-vfs / helm-core / remote-connect / connection-manager
- **Related**: openspec/changes/archive/2026-11-20-sftp-key-agent-sign-in/, ADR-0037

## Context

Helm authenticated SFTP with a password only (ADR-0037). Servers that accept
only keys could not be reached, and the UX review of 2026-11-19 (NW10) listed
the missing key and agent sign-in as a P1 gap. Adding them touches the
provider, the attempt coordinator, the saved-connection store, the wire and
every frontend, so the shape had to be decided once.

## Decision

- A connect names exactly one sign-in method: `password` (default), `key` or
  `agent`. `helm_vfs::SftpAuth` carries it in the provider; `auth` and
  `key_file` carry it on `connections.attempt.begin`, `locations.connect` and
  the saved-connection commands. Helm never falls back from one method to
  another.
- One secret field. With `key`, the existing `password` argument is the key's
  passphrase, with the same consent flag and the same in-memory hold for a
  keychain retry.
- A passphrase is stored only in the credential store, under service
  `helm.sftp` and account `key:<path>`: it belongs to the key, not to a host.
  `connections.toml` records only `auth` and `key_file`.
- The host is reached and its key checked before a passphrase is asked for,
  and only when the key is actually encrypted. The agent needs no secret.
- The agent endpoint comes from the environment (`SSH_AUTH_SOCK`; on Windows
  also the OpenSSH agent pipe, then Pageant), not from a saved field.
- The method and key path are part of the non-secret attempt coalescing key.

## Alternatives considered

- **Try methods in turn like `ssh`** (agent, then default keys, then
  password) — rejected: the form would not say what Helm did, a wrong identity
  can exhaust a server's `MaxAuthTries`, and a failure could not be attributed
  to one method.
- **A separate `passphrase` wire field** — rejected for now: a second
  secret-bearing field doubles the redaction, hold and consent paths for no
  current use. Add it when key plus password on one connect is asked for.
- **Store the passphrase per host account** — rejected: one key used for many
  servers would be asked for and stored many times.
- **Read `~/.ssh/config`** — deferred: a second configuration source with its
  own precedence rules; the explicit key file covers the reported need.
- **Chosen** — one explicit method per connect, recorded on the saved
  shortcut.

## Consequences

### Positive

- Key-only servers are reachable from the desktop, the TUI and `helm-cli`.
- Existing callers and stores are unchanged: an absent `auth` means password.
- The password path's guarantees (host first, consented storage, no secret in
  Helm files) hold for the passphrase without new machinery.

### Negative

- No fallback: a user must pick the right method.
- The agent's plain public keys are offered in agent order; certificates and
  choosing one identity are not supported yet.
- An encrypted PuTTY or PKCS#8 key with no passphrase supplied is reported as
  unreadable instead of prompting; only OpenSSH and PEM keys report
  "encrypted".
- `helm-vfs` depends directly on `futures` (already in the tree through
  `russh`) for the fixture agent's listener.
