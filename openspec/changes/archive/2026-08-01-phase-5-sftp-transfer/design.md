## Context

`SftpProvider` (ADR-0034) implements sync `VfsProvider` over russh with an
internal tokio runtime. Browse/read works; write/mkdir/delete/rename return
`Unsupported`. `helm-ops` Engine already copies via VFS read→write across
mounts when both providers support those caps. FixtureServer + `locations.connect`
exist from the browse slice.

## Goals / Non-Goals

**Goals:**
- Full write-side caps on `SftpProvider` except `watch`.
- Atomic publish when remote rename-after-staging works; otherwise honest
  `atomic_publish: false` and still correct publish-on-complete semantics for
  the engine path.
- Cross-mount Local↔SFTP copy through Engine; helm-cli e2e both directions.
- Conformance registration for SFTP where the fixture can host instances.

**Non-Goals:**
- Reconnect pool / resume-from-offset after disconnect.
- Keychain / TOFU UX; SMB; mDNS.
- Changing `VfsProvider` to async.
- Desktop chrome beyond what core/CLI already expose.

## Decisions

1. **Implement write/mkdir/delete/rename on `SftpProvider`** using the same
   sync-over-async pattern as read (block_on inside provider; hold SFTP mutex
   only for short I/O spans where possible; write handle may retain a file
   handle + runtime Handle like `SftpReadSource`).
2. **Atomic publish:** stage beside destination under a Helm staging name (or
   remote temp path), then `rename` into place on complete; set
   `atomic_publish: true` only if that path is proven. Fall back to
   create/truncate + write if staging proves unreliable on the fixture —
   then `atomic_publish: false` and document. Prefer staging+rename to match
   `vfs-write` and LocalProvider.
3. **Delete modes:** honour NonRecursive vs Recursive via SFTP remove /
   recursive walk; map errors to `VfsError`.
4. **Rename:** same-mount only (MountTable already refuses cross-mount rename);
   implement remote rename; refuse overwrite per `RenameOptions` like local.
5. **Cross-mount proof:** MountTable with LocalProvider + SftpProvider;
   `Engine` copy job both directions in tests; no engine changes unless a bug
   surfaces.
6. **E2E:** extend product loop — fixture → connect → open remote + local
   panes → `file.copy` both ways → assert markers; insecure host key only for
   fixture.
7. **Password Debug:** keep redacted (no regression).

## Risks / Trade-offs

- [Risk] Holding the SFTP session mutex across large writes serializes I/O →
  Mitigation: release where safe; single-session MVP is acceptable for 2b.
- [Risk] Non-atomic remote create visible mid-write → Mitigation: staging+rename
  or honest `atomic_publish: false`.
- [Risk] Conformance suite too slow against real fixture → Mitigation: scoped
  cases; keep e2e as product-loop gate.

## Migration Plan

- Additive capability expansion; browse clients unchanged.
- Update MVP-PLAN Tier 2 line: transfer proven via queue; reconnect still deferred.
- Docs: running-helm note for local↔SFTP copy via workspace.

## Open Questions

None — user directed autonomous finish of Phase 5 slice 2b.
