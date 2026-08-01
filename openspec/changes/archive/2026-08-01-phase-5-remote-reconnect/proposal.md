## Why

Phase 5 Tier 2 shipped SFTP browse + transfer, but a dropped SSH session still
fails the in-flight copy. MVP-PLAN exit criteria require mid-transfer survival:
pull the cable (or kill the fixture connection) → reconnect with backoff →
resume cleanly. Without a shared remote-connection layer, every future remote
provider (SMB) would re-invent that wheel.

## What Changes

- Introduce a **shared remote-connection handle** used by `SftpProvider`
  (extract from today’s one-shot connect): reconnect-with-backoff + re-auth.
- On I/O failures classified as disconnect during read/write: reconnect, reopen
  the remote file, **resume from the tracked byte offset** inside the handle
  (Engine `copy_bytes` stays sequential; offset resume is provider-transparent).
- Extend the **SFTP fixture** with a deterministic disconnect of active clients
  for fault-injection tests.
- Prove mid-copy disconnect → successful completion (crate tests + helm-cli e2e).
- Docs: MVP-PLAN Tier 2 reconnect status; running-helm note.
- **Out of scope:** OS keychain, SMB, mDNS, host-key TOFU UX, `watch`, Engine
  journal byte-checkpoints, connection-manager UI.

## Capabilities

### New Capabilities

- (none — reconnect extends the existing remote-connect / sftp-provider surface)

### Modified Capabilities

- `remote-connect`: shared connection handle; reconnect-with-backoff policy;
  fixture disconnect for product-loop proof.
- `sftp-provider`: transparent mid-transfer reconnect + offset resume on
  read/write handles; disconnect classification; `watch` remains false.

## Impact

- **Crates:** `helm-vfs` (connection handle, SftpProvider, fixture, tests),
  `helm-ops` / `helm-cli` e2e for mid-transfer disconnect; docs / MVP-PLAN.
- **Deps:** existing `russh` / `russh-sftp` (no new major deps expected).
- **ADR:** connection-handle + provider-transparent resume likely warrants an ADR
  at archive (supersedes deferred note in ADR-0035).

## Decision record

- ADR: [`docs/adr/0036-sftp-reconnect-transparent-offset-resume.md`](../../../../docs/adr/0036-sftp-reconnect-transparent-offset-resume.md)
