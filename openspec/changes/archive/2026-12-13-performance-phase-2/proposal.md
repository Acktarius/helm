# Proposal: Performance Phase 2 — Throughput Engine & Native OS Primitives

## Why

Phase 1 cut 10k recursive delete by 7.14×, wide space-usage by 6.16×, 10k durable tree copy by 4.19×, and brought `bench --small-files` back above its strict gate (969 files/s vs 705 floor). Four high-impact gaps remain against OS tools and hardware limits:

1. **Cross-drive local copy (`C: -> S:`):** `MountedProvider::fast_copy` rejects distinct `LocalProvider` mounts with `Unsupported`, forcing cross-drive copies onto generic streaming (509 MB/s vs 1,050 MB/s `robocopy` and 1,240 MB/s native buffered `CopyFileExW`).
2. **Serial moves, serial directory steps, and 64-item batch barriers:** Independent same-volume `MoveEntry`, sibling `EnsureDir`, and sibling `RemoveDir` items run serially with per-item fsync barriers (200-file move = 274 files/s vs 1,257 files/s native), and 10k-file trees still incur 157+ batch fsync drains at `MAX_BATCH_ITEMS = 64`.
3. **Wasted Windows identity syscalls:** `observe_identity` and `node_identity` call `file.metadata()`, `is_link_handle()`, and `FileStandardInfo` only to discard them (6 syscalls instead of 3 per ancestor/root check on every durable mutation).
4. **Hardcoded concurrency and serial tree scans:** `LocalProvider::parallel_items()` ignores `StorageTier`, `space-usage` is hardcoded to 2 workers even on SSD/NVMe, and `plan::scan` walks subdirectories serially.

## What Changes

1. **Cross-drive local fast copy:** Bridge distinct `LocalProvider` mounts inside `MountedProvider::fast_copy` while preserving source/destination root confinement and keeping non-local cross-mount copies fail-closed (`Unsupported`).
2. **Lightweight Windows identity probe:** Add `helm_platform::fs_no_follow::node_identity(&File)` querying only `FileIdInfo` + `FileBasicInfo` for `observe_identity` and `node_identity`.
3. **Storage-tier-aware concurrency:** Derive `LocalProvider::parallel_items()` from `StorageTier` (`Hdd`/`Removable` → 2, `Network` → 4, `Ssd`/`Nvme`/`Unknown` → 8) and scale `space-usage` workers to `provider.parallel_items().clamp(2, 8)`.
4. **Parallel moves, sibling directory batches, and 256-item batches:** Batch disjoint same-volume `MoveEntry` runs (excluding `MultiRename`), non-nested collision-free `EnsureDir` runs, and non-nested `RemoveDir` runs; raise `MAX_BATCH_ITEMS` to 256 while preserving every ordering, pause/cancel, crash-recovery, and undo invariant.
5. **Parallel tree scan in `plan.rs`:** Enumerate subdirectories concurrently in `scan_copy_to_with` and `scan_delete` when `provider.parallel_items() > 1`, preserving deterministic plan output and `stop()` cancellation.

## Impact

- Crates touched: `helm-platform`, `helm-vfs`, `helm-ops`, `helm-core`.
- Public `helm-api` wire shapes remain unchanged.
- All durability, confinement, atomic-publish, no-replace, and Undo proof guarantees are preserved and covered by unit/integration tests.

## E2E verification

- **Headless CLI (`helm-cli`, P2 primary loop):** Verified end-to-end against real local NTFS drives (`C:` and `S:`) via cross-drive `copy --queue --wait` (256 MiB: 735 MB/s vs 163 MB/s baseline, 27% faster than `robocopy`), `move --queue --wait` (2.92× faster CLI; 228.8 ms / 874 files/s engine via `bench --ops-matrix`, beating native `File.Move`), `bench --space-usage` (832 ms vs 13,051 ms baseline, 15.69× faster), `bench --small-files --check` (PASS at 762 files/s on loaded disk), and 10k tree copy/delete (`--queue`).
- **Desktop UI e2e:** `notApplicable` — no desktop UI code or `helm-api` wire contract changed in Phase 2.

No ADR — non-architectural change
