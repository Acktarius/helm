# 0034. SFTP is a sync VfsProvider; remotes are Locations

- **Status**: Accepted
- **Date**: 2026-08-01
- **Area**: helm-vfs / helm-core
- **Related**: openspec/changes/archive/2026-08-01-phase-5-sftp-provider/, ADR-0005, ADR-0032

## Context

Phase 5 Tier 2 needs first-class remote browsing beside local disks. `VfsProvider`
is sync (ADR-0005); russh is async. Locations were OS-mount-only (ADR-0032).

## Decision

- Implement `SftpProvider` in `helm-vfs` over `russh`/`russh-sftp` with an internal
  tokio runtime; expose the sync `VfsProvider` surface.
- Browse slice capabilities: list/metadata/read; watch and writes Unsupported.
- Connected remotes are `LocationKind::Remote`, mounted on the shared `MountTable`;
  `locations.connect` / `disconnect` / `open` drive the product path.
- Host keys: verify against known_hosts by default; fixtures may set
  `insecure_accept_any_host_key` (never the production default).
- Auth passwords must not appear in `Debug` output.

## Alternatives considered

- **Async VfsProvider** — rejected: breaks ADR-0005 and all callers.
- **Separate FTP-mode UI** — rejected: Phase 5 “everything is a Location”.
- **Always accept host keys** — rejected: MITM; insecure flag is test-only.

## Consequences

### Positive
- SFTP browsable via same listing/deadlines path as local/network mounts.
- CLI product loop with embedded fixture (no Docker/internet).

### Negative
- Reconnect pool, keychain/TOFU UX still deferred (writes/transfer: see ADR-0035).
- `sftp_fixture` helper linked for CI (weight vs shared FixtureServer).

## References

- Archive: `openspec/changes/archive/2026-08-01-phase-5-sftp-provider/`
- Specs: `openspec/specs/sftp-provider/spec.md`, `openspec/specs/remote-connect/spec.md`
