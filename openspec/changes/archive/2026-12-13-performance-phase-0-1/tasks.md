# Tasks: Performance Phase 0 & Phase 1

## 1. Phase 0 — Instrumentation, telemetry fix & benchmark coverage
- [x] 1.1 Fix `macos_fast_copy` fallback reporting (`local_fast_copy.rs`) so fallback copies do not report `FastCopyMechanism::CloneFile`.
- [x] 1.2 Add deterministic work-count tests / counters for `validated_provider_identity` calls, `capabilities_at` calls, and watch-patch name lookups.
- [x] 1.3 Add `helm-cli bench --ops-matrix` covering multi-subdir durable tree copy, recursive permanent delete, and multi-file same-volume move.

## 2. Phase 1 — `BulkDirReader` buffer reuse
- [x] 2.1 Change `BulkDirReader::open` default buffer to 64 KiB and add thread-local buffer reuse on EOF/Drop (`helm-platform/src/dir_enum.rs`).
- [x] 2.2 Verify `helm-platform` unit tests pass and `helm-cli bench --space-usage` recovers from 6.68 s to ≤ 2.0 s (measured **1.48 s**, beating Dec 2's 1.88 s record).

## 3. Phase 1 — Namespace lock, mount identity & capability caching
- [x] 3.1 Cache the Windows named mutex handle in `helm-platform/src/namespace_lock.rs` and Unix `/` lock fd + process mutex in `helm-vfs/src/local.rs`.
- [x] 3.2 Expose `routing_revision` on `VfsProvider` / `MountedProvider` and cache `validated_provider_identity` per job (outside `shared.jobs` lock) in `helm-ops/src/engine.rs`.
- [x] 3.3 Cache `capabilities_at` per parent folder within a job and skip `backup_ownership` construction when conflict policy cannot overwrite.
- [x] 3.4 Add regression tests verifying mid-job mount change invalidates cached identity and work-count tests proving O(1) identity & capability probes per folder.

## 4. Phase 1 — Proof-producing small-file fast copy & timestamp preservation
- [x] 4.1 Add `require_proof` support to `FastCopyOptions` and `LocalProvider::fast_copy` using a thread-local buffer, incremental BLAKE3 proof, and `mtime` preservation (Windows ≤ 64 KiB matching `UNDO_PROOF_STREAM_LIMIT_BYTES` so >64 KiB retains `CopyFileExW` progress semantics; strong-path proof checks moved outside `mutation_lock`).
- [x] 4.2 Wire `local.rs` / `local_fast_copy.rs` / `runner.rs` so durable-Undo small copies take the proof-producing fast path instead of falling back to generic streaming.
- [x] 4.3 Add unit and integration tests verifying proof equivalence, undo reversal, crash/staging cleanup, and preserved `mtime`.

## 5. Phase 1 — Fast direct delete, Windows POSIX delete & quadratic fixes
- [x] 5.1 Implement Windows `FILE_DISPOSITION_POSIX_SEMANTICS` direct file deletion with fallback (`helm-platform/src/fs_no_follow.rs`) and remove pre-stat in `delete_resolved` (`helm-vfs/src/local.rs`).
- [x] 5.2 Propagate `stop` into `scan_delete` (`helm-ops/src/plan.rs`) and add a cancellation test.
- [x] 5.3 Fix `O(k·n)` watch-patch name lookup in `helm-core/src/listing.rs` with a linear single-pass dedup test.
- [x] 5.4 Index Linux Trash receipt discovery (`helm-platform/src/trash/move_ops.rs`), reuse one Windows STA worker (`trash/windows.rs`), and make `expand_move` single-pass (`helm-ops/src/plan.rs`).

## 6. Verification & Before/After Measurement
- [x] 6.1 Run crate tests (`helm-platform`, `helm-vfs`, `helm-ops`, `helm-core`, `helm-cli`) and `cargo clippy` across all touched crates (`--all-targets -- -D warnings`).
- [x] 6.2 Run release benchmarks (interleaved OLD vs NEW) for `--small-files`, 10k-subdir copy, 10k recursive delete, 200-file move, `--space-usage`, and `S:\archive` listing; record results and commit.
