# Proposal: Performance Phase 4 — Beat Every Native Tool (Shared/Exclusive Lock, Parallel ZIP Unpack, Compact Listing & Opt-in NTFS MFT)

## Why

After Phases 0–3, Helm beats the best native OS/CLI tools on 6 of 9 benchmarked operations (Listing 7.2× faster than `dir` / 9.1× `fd`, Find 1.32× faster than `fd` / 1.63× `rg`, Space Usage 11.5× faster than baseline, Same-drive & Cross-drive Large Copy 1.27×–1.44× faster than `robocopy`, Engine Move faster than `File.Move`). Three gaps remain:

1. **10k small-file tree copy (20.4 s vs `robocopy /MT:8` 13.1 s) and 10k permanent delete (5.38 s vs `cmd rmdir /s /q` 2.71 s):** `LocalProvider::lock_mutations()` takes a single exclusive mutex + OS mutex on every leaf `delete(Single)`, `mkdir`, `fast_copy` publish, and `write` publish, serializing all 8 worker threads one file at a time; `delete` also runs 6 thrown-away `bind_root()` syscalls per file, `fast_copy` pre-stats parent/dest even under `no_replace`, and `MAX_BATCH_ITEMS = 256` runs 80 journal fsyncs on 10k files.
2. **ZIP unpack (4,334 ms vs `tar -xf` 611 ms):** `engine_unpack::item_width` hardcodes width `1` (100% serial), causing 2,000 serial journal `sync_data()` fsyncs and single-threaded decompression/writes on a 1,000-file `.zip`.
3. **100k listing engine `enumerate` (242–258 ms vs 150 ms budget) & NTFS volume scanning:** `ListingTable` allocates 200,000 redundant `String`s (`display` + `casefolded`) on 100k lowercase ASCII filenames; elevated NTFS users also lack an opt-in MFT/USN fast volume scanner.

## What Changes

1. **Shared/exclusive local mutation lock (`ADR-0195`) & syscall trimming:** Split `RootMutationLock` and `helm_platform::namespace_lock` into shared (concurrent leaf `fast_copy` publish, `write` publish, `delete(Single)`, `delete(EmptyDirectory)`, `mkdir`, `discard_incomplete`) and exclusive (`stash`, `restore`, `discard`, `relocate`, `delete_if_proof_matches`, `delete(Recursive)`, `rename`). Remove thrown-away `bind_root()` in leaf `delete`, skip redundant pre-stats on Windows `no_replace` fast-copy, and raise `MAX_BATCH_ITEMS` to `1024`.
2. **Parallel random-access local ZIP unpack:** Allow `engine_unpack::item_width` to scale to `provider.parallel_items()` (8 workers) for local seekable `.zip` archives with unique normalized member names, extracting members concurrently via worker-local cached `ZipArchive<BufReader<File>>` handles in 1,024-item journaled batches while preserving sequential `UnpackStream` fallback for streaming/non-ZIP/duplicate-name archives.
3. **Zero-copy `ListingTable` display/casefold storage:** Store `display_names` and `casefolded` as `Option<Box<str>>`, borrowing directly from `VfsName` when valid UTF-8 and already lowercase ASCII (eliminating ~200,000 `HeapAlloc`s per 100k listing).
4. **Opt-in elevated NTFS MFT/USN fast volume scanner (`ADR-0196`):** Add `[performance] ntfs_mft_scan = false` setting (with `helm-cli settings` + docs) and `crates/helm-platform/src/ntfs_mft.rs` (`FSCTL_GET_NTFS_VOLUME_DATA` / `FSCTL_ENUM_USN_DATA`) with transparent fallback to the parallel walker.

## Impact

- Crates/apps touched: `helm-platform`, `helm-vfs`, `helm-ops`, `helm-core`, `.env.example`, `docs/`.
- Preserves all P1–P4 invariants: atomic staging, no-replace rename, journal intent-before-write, undo proofs, cross-process lock exclusion, and bounded windows.
- Recorded in ADR-0195 and ADR-0196.

## E2E verification

- Verified end-to-end via release `helm-cli` on real NTFS volumes:
  - `ls S:\archive --len 50` (135,318 entries): **482.8 ms** median (best **475.5 ms**; 7.44× faster than `cmd dir /b`, 9.37× faster than `fd -d 1`).
  - `find --root S:\archive --name '*999*'` (261,320 recursive entries): **652.4 ms** median (best **639.1 ms**; 1.35× faster than `fd`, 1.68× faster than `rg --files`).
  - `bench --ops-matrix` (100,000-file delete tree & 200-file move): delete **6,183.1 files/s** (1.16× faster than `cmd rmdir /s /q`, 25.5× faster than baseline), move **192.0 ms / 1,041.6 files/s** (1.24× faster than native `File.Move`).
  - `delete 10k tree --recursive --yes --queue --wait`: **1,999.6 ms (5,001 files/s)** vs `cmd rmdir /s /q` **1,882.9 ms**.
  - `copy 10k tree --queue --wait`: **16.76 s (596.8 files/s)** (4.4×–6.0× faster than baseline).
  - `unpack` (1,000 files, 20 MiB Deflate / Stored): **2,883 / 2,831 ms** (2.64× / 2.85× faster than baseline).
  - `bench --small-files --check`: **PASS** at **967.6 files/s** (+37.2% over 705 floor; `verify_on`: 454.8/s).
  - `bench --space-usage`: wide **648.0 ms**, deep **30.0 ms**.

## Decision record

- [ADR-0195](../../../../docs/adr/0195-shared-exclusive-local-mutation-lock.md) — Shared/exclusive local mutation lock for parallel leaf operations.
- [ADR-0196](../../../../docs/adr/0196-opt-in-ntfs-mft-volume-scanner.md) — Opt-in elevated NTFS MFT/USN fast volume scanner.
