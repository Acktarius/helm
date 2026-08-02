# 0035. SFTP writes use staging atomic publish; transfer is ordinary Engine jobs

- **Status**: Accepted
- **Date**: 2026-08-01
- **Area**: helm-vfs / helm-ops
- **Related**: openspec/changes/archive/2026-08-01-phase-5-sftp-transfer/, ADR-0005, ADR-0012, ADR-0014, ADR-0015, ADR-0034

## Context

ADR-0034 shipped SFTP browse/read only. Phase 5 Tier 2b needs write/mkdir/delete/rename
and local↔remote copy. The op engine already copies via VFS across mounts; the gap was
provider capabilities and honest atomic publish on a remote filesystem.

## Decision

- Expand `SftpProvider` write-side capabilities (`write`/`mkdir`/`delete`/`rename`);
  `watch` remains false.
- Honour `atomic_publish` with the same staging contract as LocalProvider
  (`.helm-staging.*` beside the destination, rename on finish, hide from list/metadata/read,
  `discard_incomplete` for tagged orphans).
- Local↔SFTP copy is an ordinary `helm-ops` Engine job through `MountTable` /
  `Workspace::vfs_provider` / `file.copy` — no SFTP-specific transfer path.
- Register SFTP in the shared write conformance suite (ADR-0015).
- Empty-dir `DeleteMode::Single` must ignore `.`/`..` (OpenSSH-style readdir).

## Alternatives considered

- **Direct create/truncate without staging** — rejected for advertised atomic publish;
  mid-write destinations would be visible and abandon would leave orphans at the final name.
- **Side-channel SFTP client for copy** — rejected; breaks P2 (“everything through VFS/queue”)
  and would fork progress/conflict/cancel semantics.
- **Async VfsProvider for remotes** — rejected; ADR-0005 stands.

## Consequences

### Positive
- Same F5 / `file.copy` product path works across local and SFTP panes.
- Conformance + fixture e2e lock write and cross-mount transfer without Docker/internet.

### Negative
- Single SFTP session still serializes large transfers; reconnect/resume deferred (Tier 2c).
- russh-sftp client `ReadDir` also filters dots; Helm still skips defensively for other clients.

## References

- Archive: `openspec/changes/archive/2026-08-01-phase-5-sftp-transfer/`
- Specs: `openspec/specs/sftp-provider/spec.md`, `vfs-write`, `operation-engine`
