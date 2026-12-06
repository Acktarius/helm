# 0176. Verify transfers before publishing the destination

- **Status**: Accepted
- **Date**: 2026-12-05
- **Area**: Operation engine / VFS / transfer requests
- **Related**: [Transfer filters, verification and speed limits](../../openspec/changes/archive/2026-12-06-transfer-filters-verify-and-throttle/proposal.md), [ADR-0012](0012-atomic-publish-is-a-provider-obligation.md), [ADR-0013](0013-a-failed-chunk-is-terminal-for-publication.md)

## Context

Copy and move need filename filters, an option to verify transferred bytes, and adjustable speed limits. These options must preserve atomic publication, overwrite handling, undo and recovery. The engine already stages writes, streams file data and exposes an injectable monotonic clock.

## Decision

- During planning, apply include and exclude patterns with the basename wildcard matcher shared with Find in `helm-vfs::name`. Prune excluded folders before listing them and journal the resulting plan. Filtered moves handle files individually and remove source folders only if they are empty.
- When verification is requested, hash source chunks in the generic copy loop. Before taking an overwrite backup or publishing the destination, ask the provider to read back the staged file in chunks. Compare both SHA-256 digests using the shared streaming hasher in `helm-ops`. A mismatch, read error or interruption discards the staging file and leaves the existing destination and undo state intact. A copy-then-delete move removes its source only after a verified publish. Rename-only moves transfer zero bytes and need no read-back.
- Use the generic copy loop for verified items and for items that start under a speed limit. Unlimited, unverified items can still use the provider fast path. If a limit is added during a fast copy, charge completed segments as debt and wait before the next segment.
- Refill shared per-job and global token buckets from the engine's monotonic clock. Charge chunks in the generic loop, including verification read-back. The burst is the larger of 250 ms of the configured rate and one 64 KiB chunk. Wake waiting transfers on limit changes, pause and cancel. Journal the accepted transfer options and per-job limit changes.

## Alternatives considered

- **Use Find's Git ignore rules or add a glob library.** Git ignore rules depend on a local Git worktree. A new library would introduce a second pattern language for a task already served by basename wildcards.
- **Verify after publish and roll back on failure.** This exposes a bad copy under its final name and allows other processes to race the rollback.
- **Keep the provider fast path for verified items.** A reflink can share extents with the source, and offloaded copy would require an extra source read to compute the source digest. The generic loop hashes the bytes Helm actually reads and writes.

## Consequences

### Positive

- Failed verification leaves the previous destination and the move source intact. Successful copies follow the provider's existing atomic publication rules.
- Find and transfer filtering use the same wildcard rules. A stepped clock can reproduce rate-limit waits in tests.

### Negative

- Verified copies give up reflink and offload and require an extra destination read. Over SFTP that means downloading the staged remote file. Local read-back may be served from the OS page cache.
- Applying a limit during a fast copy allows a burst of up to one provider segment.

### Neutral

- Verification requires the destination provider to advertise staged read-back. Local and SFTP are the initial providers. The wildcard matcher and streaming SHA-256 reuse existing code and dependencies.

## References

- [OpenSpec design](../../openspec/changes/archive/2026-12-06-transfer-filters-verify-and-throttle/design.md)
