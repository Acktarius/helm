# Tasks: Performance Phase 2 — Throughput Engine & Native OS Primitives

## 1. Cross-drive local fast copy & lightweight Windows identity
- [x] 1.1 Add `#[doc(hidden)] fn local_provider_ref(&self) -> Option<&crate::LocalProvider>` on `VfsProvider` and bridge local-to-local cross-mount copies in `MountedProvider::fast_copy` + `LocalProvider::fast_copy_from_local`.
- [x] 1.2 Add `helm_platform::fs_no_follow::node_identity` (Windows `FileIdInfo` + `FileBasicInfo` only) and use it in `local_undo::observe_identity` and `local_undo::node_identity`.
- [x] 1.3 Update `local_fast_copy_errors::mounted_provider_routes_native_copy_and_refuses_cross_mount_copy` and add cross-mount local-to-local (including proof-required) and local-to-non-local tests.

## 2. Storage-tier-aware concurrency
- [x] 2.1 Lazily detect `StorageTier` in `LocalProvider` and derive `parallel_items()` (`Hdd`/`Removable` → 2, `Network` → 4, `Ssd`/`Nvme`/`Unknown` → 8) with unit tests for tier mapping.
- [x] 2.2 Scale `helm-core` space-usage scanner workers from fixed 2 to `provider.parallel_items().clamp(2, 8)` without breaking cancellation/generation tests.

## 3. Parallel moves, sibling directory batches, and 256-item batches
- [x] 3.1 Raise `MAX_BATCH_ITEMS` to 256 and support homogeneous parallel batches for disjoint `MoveEntry` (non-`MultiRename`), non-nested `EnsureDir`, and non-nested `RemoveDir` in `helm-ops/src/engine.rs`.
- [x] 3.2 Update `parallel_support` / `parallel_batch` tests and add Phase 2 regression tests covering parallel moves (including cross-device expansion fallback), sibling dir batching, and undo order equivalence.

## 4. Parallel tree scanning
- [x] 4.1 Parallelize multi-directory enumeration in `plan::scan_copy_to_with` and `plan::scan_delete` using scoped threads bounded by `provider.parallel_items().min(8)`, preserving deterministic order and `stop()` cancellation.
- [x] 4.2 Add unit tests verifying deterministic plan parity between serial (`width = 1`) and parallel (`width > 1`) scans and prompt `stop()` cancellation.

## 5. Verification & Before/After Measurement
- [x] 5.1 Run crate tests (`helm-platform`, `helm-vfs`, `helm-ops`, `helm-core`, `helm-cli`), `cargo fmt --check`, and `cargo clippy --all-targets -- -D warnings` on all touched crates.
- [x] 5.2 Build release `helm-cli` and run interleaved benchmarks: cross-drive `C: -> S:` (256 MiB), 10k tree copy (`--queue`), 10k permanent delete (`--queue`), 200-file same-volume move (`--queue`), `bench --small-files --check`, `bench --space-usage`, and `bench --ops-matrix`; update `docs/performance-plan.md`, archive, and commit.
