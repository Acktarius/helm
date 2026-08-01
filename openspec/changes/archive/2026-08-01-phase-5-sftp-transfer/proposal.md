## Why

Phase 5 Tier 2a shipped SFTP browse only — writes and the op queue still refuse
remote destinations. Without write/mkdir/delete/rename on `SftpProvider`, Helm
cannot prove the headline differentiator: local↔remote copy through the same
panes and operation queue as local disks.

## What Changes

- Expand **`SftpProvider`** capabilities: `write`, `mkdir`, `delete`, `rename`
  (and `atomic_publish` via staging+rename when feasible); `watch` stays false.
- Prove **cross-mount copy** LocalProvider ↔ SftpProvider through the existing
  `helm-ops` Engine / job queue (no special SFTP transfer path).
- **CLI product loop**: fixture SFTP + dual-pane workspace; `file.copy` both
  directions; assert presence via listing / read.
- Docs: MVP-PLAN Tier 2 transfer status; running-helm copy notes.
- **Out of scope:** reconnect/pool, keychain, host-key TOFU UX, SMB, mDNS,
  resume-from-offset across reconnect.

## Capabilities

### New Capabilities

- (none — transfer reuses `operation-engine` + expanded `sftp-provider`)

### Modified Capabilities

- `sftp-provider`: write-side VFS surface; capabilities flags; atomic publish
  via remote staging+rename when supported.
- `vfs-provider`: SFTP is a first-class provider with write caps (still no watch).
- `vfs-write`: SFTP participates in the shared write conformance suite for
  supported requirements (atomic publish / mkdir / delete / rename as applicable).
- `operation-engine`: cross-mount copy involving an SFTP mount is an ordinary
  job through VFS (no provider-type branch in the engine).

## Impact

- **Crates:** `helm-vfs` (SftpProvider write path + tests), `helm-ops` /
  `helm-core` tests for cross-mount copy, `helm-cli` e2e script, docs.
- **Deps:** existing `russh` / `russh-sftp` (no new major deps expected).
- **ADR:** write/transfer architectural choice recorded at archive.

## Decision record

- ADR: [`docs/adr/0035-sftp-write-transfer-via-engine.md`](../../../../docs/adr/0035-sftp-write-transfer-via-engine.md)
