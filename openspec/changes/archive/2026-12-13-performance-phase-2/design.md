# Design: Performance Phase 2 — Throughput Engine & Native OS Primitives

## 1. Cross-drive local fast copy (`MountedProvider::fast_copy`)
- Add a hidden defaulted trait method `#[doc(hidden)] fn local_provider_ref(&self) -> Option<&crate::LocalProvider> { None }` on `VfsProvider`, returning `Some(self)` only on `LocalProvider`.
- In `MountedProvider::fast_copy`, when `!Arc::ptr_eq(&from_provider, &to_provider)`:
  - If both providers return `Some(local)` from `local_provider_ref()`, call `dst_local.fast_copy_from_local(src_local, &from_relative, &to_relative, opts, on_segment)`.
  - `src_local` binds its own root (`src_local.bind_root()`) and resolves `from_relative` (enforcing source root confinement and internal-path rejection).
  - `dst_local` binds its own root (`dst_local.bind_root()`), resolves `to_relative`, and executes `fast_copy_local` under `dst_local`'s `mutation_lock` and `bound_root`.
  - Any non-local mount on either side still returns `VfsError::Unsupported { op: "fast_copy" }`.
- Keep Windows `CopyFileExW` buffered: live probe on `C: -> S:` (256 MiB) measured **1,240 MB/s** buffered vs **238 MB/s** with `COPY_FILE_NO_BUFFERING`.

## 2. Lightweight Windows node identity (`fs_no_follow::node_identity`)
- Add `pub fn node_identity(file: &File) -> io::Result<(u64, u128, u32)>` on Windows querying only `FileIdInfo` + `FileBasicInfo` (2 `GetFileInformationByHandleEx` calls instead of `file.metadata()` + `is_link_handle()` + `FileIdInfo` + `FileBasicInfo` + `FileStandardInfo`).
- Route `local_undo::observe_identity` and `local_undo::node_identity` through `open_node` + `node_identity`.

## 3. Storage-tier-aware concurrency
- Cache `StorageTier` once per `LocalProvider` via `OnceLock<StorageTier>` using `helm_platform::drive_media` / `drives::storage_tier_for_path`.
- Map tiers to `parallel_items()`: `Hdd | Removable => 2`, `Network => 4`, `Ssd | Nvme | Unknown => 8` (always `> 1`, preserving `parallel_items` contract tests while protecting HDDs and USB drives from thrashing).
- In `crates/helm-core/src/usage/scanner.rs`, scale scan worker count to `provider.parallel_items().clamp(2, 8)` (keeping `WORKERS = 2` as minimum/FakeVfs default).

## 4. Higher-throughput parallel batching (`helm-ops/src/engine.rs`)
- Raise `MAX_BATCH_ITEMS` from `64` to `256` (updating `parallel_support/mod.rs` and `parallel_batch.rs`).
- Extend `parallel_batch` cleanly with homogeneous per-batch eligibility:
  - **File copies (`CopyFile`, ≤16 MiB, no collision) & file deletes (`Remove` non-dir):** batched up to `MAX_BATCH_ITEMS`.
  - **Same-volume moves (`MoveEntry`, unguarded, no collision, non-`MultiRename`):** batched when all sources and targets in the batch are pairwise disjoint and non-nested (no path is an ancestor of another). If a move unexpectedly hits cross-device (`Executed::Expanded`), the existing halt-and-retry-serially path re-runs that item alone after the batch drains.
  - **Sibling directory creation (`EnsureDir`, unguarded, no collision) and sibling directory removal (`Remove` dir, unguarded):** batched when all targets in the batch are pairwise non-nested (sibling dirs at the same depth). Because a parent `EnsureDir` always precedes its children and finishes in an earlier batch, and a parent `RemoveDir` always follows its children in post-order, parent-before-child and child-before-parent invariants remain strictly preserved.
- Homogeneous batching ensures a `CopyFile` never mixes into an `EnsureDir` batch (zero risk of racing a file against its own parent dir creation) and a `RemoveDir` never mixes into a `RemoveFile` batch.

## 5. Parallel tree scanning (`helm-ops/src/plan.rs`)
- In `scan_copy_to_with` and `scan_delete`, when `provider.parallel_items() > 1` and a directory level has ≥ 2 subdirectories to descend into, list those subdirectories concurrently using scoped threads (bounded to `provider.parallel_items().min(8)`), preserving exact deterministic directory traversal order and respecting `stop()`.
