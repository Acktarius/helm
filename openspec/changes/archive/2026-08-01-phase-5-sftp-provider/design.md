## Context

`VfsProvider` is sync and object-safe (ADR-0005). Locations today map OS drives to
LocalProvider roots only. Listing deadlines (ADR-0033) already protect hung `list`.
Tech stack names `russh` / `russh-sftp`.

## Goals / Non-Goals

**Goals:** Browse SFTP as a Location; list/stat/read; CLI e2e against fixture server;
capabilities correctly degrade (no watch).

**Non-Goals:** Copy/queue, reconnect pool, keychain, host-key TOFU UX, mDNS, SMB, desktop chrome.

## Decisions

1. **`SftpProvider` in `helm-vfs`** implementing `VfsProvider`; internal tokio runtime
   (or shared lazy runtime) to drive russh — callers stay sync.
2. **Read-only capabilities for this slice:** `list`/`metadata`/`read` true; write/mkdir/
   delete/rename/watch/atomic_publish false → Unsupported.
3. **LocationKind::Remote** (or `Sftp`) for connected remotes; id stable from
   normalized `user@host:port/path` (or equivalent).
4. **Connect command** registers mount + Location; disconnect unmounts. Open uses
   existing navigate after mount is present.
5. **CI fixture:** embedded russh SFTP server (or testkit helper) serving a temp tree;
   `HELM_SFTP_*` / CLI flags for e2e — never real network hosts in CI.
6. **Host keys in tests:** dedicated known_hosts for fixture or explicit test-only
   accept; production path documents known_hosts file (TOFU polish deferred).

## Risks / Trade-offs

- [Risk] Sync-over-async deadlocks → Mitigation: dedicated runtime; never block on
  caller-held locks inside provider.
- [Risk] Large listing hangs → Mitigation: existing ListingSession deadlines.
- [Risk] Feature compile cost → Mitigation: optional `sftp` feature only if needed;
  prefer default-on for helm-cli.

## Migration Plan

- Additive; existing Local/Locations paths unchanged.
- Docs: running-helm + MVP-PLAN Tier 2 browse status.

## Open Questions

None for this slice (follow-ups scheduled in brainstorm).
