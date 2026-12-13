# Proposal: Performance Phase 0 & Phase 1 — Instrumentation and Per-File Overhead Removal

## Why

Live release benchmarks on `d67c73af` (Windows 10 VMware host, NTFS `S:`/`C:`) show that Helm's small-file copy, recursive permanent delete, multi-file same-volume move, and wide space-usage scans are 3.5×–17× slower than OS references, and even Helm's own `helm-cli bench --small-files` gate currently fails at **459.8 files/s** against its **705 files/s** strict floor:

- Small-file tree copy (10k × 5 KiB, 100 subdirs, `--queue`): **172 files/s** vs `robocopy /E /MT:8` **2,329 files/s** (**13.5× slower**)
- Permanent recursive delete (10k tree, 100 subdirs): **291 files/s** vs `cmd rmdir /s /q` **4,960 files/s** (**17.1× slower**)
- Multi-file same-volume move (200 files, `--queue`): **90 files/s** vs native `File.Move` **1,257 files/s** (**13.9× slower**)
- Space usage wide (10k subfolders): **6,682 ms** vs **1,884 ms** on Dec 2 (**3.55× regression**)

Root causes are self-inflicted per-file and quadratic overheads (not OS limits): allocating a zeroed 1 MiB buffer per directory in `BulkDirReader`, re-probing every mounted drive twice per file (once under the queue-wide `jobs` mutex), creating/closing a Windows named kernel mutex and re-opening the provider root 4× per mutation, calling `capabilities_at` up to 3× per file, dropping Undo-enabled ≤64 KiB copies out of fast-copy into generic streaming, redundant `symlink_metadata` before delete, and quadratic watch-patch / Trash-receipt / move-expansion loops.

## What Changes

1. **Phase 0 instrumentation & bench coverage:** Add deterministic work-count hooks for identity probes, capability probes, lock acquisitions, and fsyncs; fix macOS fallback `FastCopyMechanism` reporting; extend `helm-cli bench` with multi-subdir copy, cross-drive copy, recursive delete, and multi-file move measurements.
2. **Reusable 64 KiB `BulkDirReader` buffer:** Replace per-open 1 MiB zeroed allocation with a reusable 64 KiB thread-local buffer (Windows NTFS issues the exact same 395 queries on 135k entries at 64 KiB vs 1 MiB).
3. **Job-scoped storage identity & per-parent capability cache:** Validate `provider_identity` once at job start and on `MountedProvider::routing_revision()` / batch boundaries (outside the `jobs` mutex); cache `capabilities_at` per parent folder within a job.
4. **Process-cached namespace lock handle & fast `LocalProvider` mutations:** Keep one Windows named-mutex handle (`Local\helm-local-namespace-v1`) and one Unix `/` lock fd per process; shrink mutation-lock hold sections and eliminate redundant root opens where confinement is already proven.
5. **Proof-producing small-file fast copy with `mtime`/attribute preservation:** Support local small-file fast copy (up to 256 KiB) with worker-reused buffers and incremental BLAKE3 proof so durable Undo no longer forces fallback to generic streaming, and preserve timestamps/attributes on copied files.
6. **Fast direct delete + Windows POSIX delete semantics + cancellable delete scan:** Remove redundant `symlink_metadata` before `remove_file`; use `SetFileInformationByHandle(FileDispositionInfoEx)` with `FILE_DISPOSITION_POSIX_SEMANTICS` on Windows; thread `stop` into `scan_delete`.
7. **Eliminate quadratic traps:** Hash-mapped watch-patch removals (`ListingTable`), indexed Linux Trash receipt lookup (`linux_trash_many`), reusable Windows STA Trash worker, and single-pass `expand_move`.

## Non-Goals (Deferred to Phases 2–4)

- Cross-drive `MountedProvider::fast_copy`, rolling DAG scheduler, storage-tier-aware unbuffered I/O (Phase 2).
- Listing string arena, `list_pool` bypass on Windows, desktop filter debounce removal, recent-listing cache, TUI wake-up, ZIP index (Phase 3).
- Streaming copy-while-scanning and opt-in NTFS MFT/USN scanning (Phase 4, dedicated ADRs).

## Impact

- Crates touched: `helm-platform`, `helm-vfs`, `helm-ops`, `helm-core`, `apps/helm-cli`.
- Public `helm-api` wire shapes remain unchanged (no snapshot breaks).
- All durability, confinement, atomic-publish, no-replace, and Undo proof guarantees are preserved and guarded by regression tests.

## E2E verification

- **Headless CLI (`helm-cli`, P2 primary loop):** Verified end-to-end against real local NTFS storage via `helm-cli bench --small-files --check` (PASS at 969.2 files/s vs 705 floor), `helm-cli copy --queue --wait` (10k × 5 KiB tree, 4.19× faster), `helm-cli delete --recursive --yes --queue --wait` (10k tree, 7.14× faster), `helm-cli move --queue --wait` (200 files, 1.23× faster), `helm-cli bench --space-usage` (10k subfolders, 6.16× faster), and `helm-cli bench --ops-matrix` unit test.
- **Desktop UI e2e:** `notApplicable` — no desktop UI code or `helm-api` wire contract changed in Phase 0/1.

No ADR — non-architectural change
