## Context

SFTP browse/transfer/reconnect shipped, but passwords are only supplied as
transient connect args (CLI/env/JSON) and host keys only verify against
OpenSSH `known_hosts` — there is no learn/accept-new path and unknown vs
changed keys collapse to `HostKeyUntrusted`. MVP-PLAN requires OS keychain
via `keyring` and TOFU with a clear fingerprint prompt / accept-new path.
`helm-platform` already uses injectable ports (`Trash` / `FakeTrash`).

## Goals / Non-Goals

**Goals:**
- Portable credential store: OS keychain production + in-memory fake for tests.
- `locations.connect` / helm-cli: explicit password → else keychain → typed miss;
  optional store-on-success; never write secrets to Helm config files.
- Host-key TOFU: accept-new learns unknown into known_hosts; mismatch → typed
  error with fingerprint; insecure accept-any remains fixture-only.
- Docs + MVP-PLAN; e2e without requiring live Secret Service in CI.

**Non-Goals:**
- SMB / mDNS / connection-manager UI / SSH key-file auth / connection pooling.
- Auto-TOFU without an accept-new (or equivalent) consent path.
- Overwriting a changed host key via accept-new (OpenSSH accept-new semantics).

## Decisions

1. **`helm-platform::credentials` port (Approach A)** — trait
   `CredentialStore` with `OsKeychain` (`keyring`) and `FakeCredentialStore`.
   Service `helm.sftp`; account `{username}@{host}:{port}`. Secrets never
   appear in `Debug`/`Display` of errors.
   *Alternatives:* direct `keyring` in core (harder to mock; blurs platform);
   new crate (overkill).

2. **Resolution order** — (1) non-empty password on connect args after CLI/env
   merge, (2) keychain get, (3) typed `CredentialNotFound` (mapped into core/
   command error). `store_password: true` calls `set` only after successful
   auth.

3. **TOFU via OpenSSH known_hosts** — russh `check_known_hosts(_path)` /
   `learn_known_hosts(_path)`. Map `KeyChanged` → `VfsError::HostKeyMismatch`
   (fingerprint); unknown → `HostKeyUntrusted` (fingerprint). Flag
   `accept_new_host_key`: learn + accept when unknown; still refuse mismatch.
   Tests use tempfile known_hosts paths.

4. **CLI surface** — `--sftp-store-password`, `--sftp-accept-new-host-key`
   (+ env twins); password flags/env unchanged for fixtures. Document in
   `running-helm.md`.

5. **CI** — unit/integration use `FakeCredentialStore`; e2e may use env
   password against fixture and separately prove accept-new + keychain store
   via fake/injected store or a scripted helm-cli path that does not need
   Secret Service. Prefer feature-gate / inject over live dbus.

## Risks / Trade-offs

- [Risk] Secret Service unavailable on headless CI → Mitigation: Fake store
  default for tests; OsKeychain only in production wiring.
- [Risk] Learning into real `~/.ssh/known_hosts` in accidental tests →
  Mitigation: tests always pass `known_hosts_path` tempfile.
- [Risk] Optional password field is **BREAKING** for serde if password becomes
  optional — Mitigation: keep `password` with `#[serde(default)]` empty string
  meaning “look up keychain”, or `Option<String>` with default None; prefer
  empty/default so existing fixture JSON with password still works.
- [Risk] Fingerprint format churn → Mitigation: stable SHA256 OpenSSH-style
  string in error fields; document once.

## Migration Plan

- Additive connect args/flags; existing fixture scripts with password +
  insecure host key keep working.
- Update MVP-PLAN Tier 2: keychain + TOFU shipped; pooling/SMB still deferred.
- Archive → ADR for credential port + OpenSSH TOFU/accept-new.

## Open Questions

- None — approvals waived; design locked in session brainstorm notes.
