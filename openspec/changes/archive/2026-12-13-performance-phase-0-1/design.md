# Design: Performance Phase 0 & Phase 1

## 1. `BulkDirReader` buffer reuse (`helm-platform/src/dir_enum.rs`)

- Live Windows NTFS measurement on `S:\archive` (135,320 entries) showed `GetFileInformationByHandleEx(FileFullDirectoryInfo)` executes **395 queries** with both 64 KiB (`325.3 ms`) and 1 MiB (`329.2 ms`) buffers.
- Allocating a zeroed 1 MiB `Vec<u64>` per `BulkDirReader::open` triggers `VirtualAlloc` + 256 zero-page faults on every folder, causing 10 GB of allocation churn in a 10,000-folder space-usage scan.
- Change default `BulkDirReader::open` buffer size to **64 KiB** and recycle buffers via a bounded thread-local pool (`RefCell<Vec<Vec<u64>>>`, max 2 buffers per thread) on `Drop` / EOF, while keeping `with_buffer_size` exact for tests.

## 2. Process-cached namespace lock (`helm-platform/src/namespace_lock.rs`, `helm-vfs/src/local.rs`)

- Windows: cache a single process-wide `HANDLE` (opened once via `OnceLock`) for `Local\helm-local-namespace-v1`. `acquire()` calls `WaitForSingleObject` on the cached handle; `Drop` calls `ReleaseMutex` without closing the handle. Still serializes across all Helm processes and recovers `WAIT_ABANDONED` identically.
- Unix: cache one process-wide read-only fd for `/`? Caution: `flock(2)` locks are associated with an **open file description**, so sharing one fd across threads/acquires in the same process does NOT serialize within a process (already serialized by `RootMutationLock::thread_lock`!). Wait: if two `LocalProvider` instances exist in the same process, each has its own `thread_lock`, so Unix must ALSO hold a process-wide `Mutex<()>` alongside a cached fd (or keep one global `Mutex<()>` + cached `/` fd for cross-process `flock`). Using a single process-wide `Mutex<()>` + cached `/` fd guarantees both intra-process and cross-process mutual exclusion with zero `open("/")`/`fstat`/`close` syscalls per file.

## 3. Job-scoped storage identity & per-parent capability cache (`helm-vfs/src/mount.rs`, `helm-ops/src/engine.rs`)

- Add `MountedProvider::routing_revision(&self) -> u64` (already tracked or trivially backed by an `AtomicU64` bumped on mount/unmount) and expose `VfsProvider::routing_revision(&self) -> u64` (default `0`).
- Inside `Engine::run_job`, maintain a `JobIdentityCache` holding `(routing_revision, Result<ProviderIdentity, ProviderIdentityIssue>)`, validated once at job start and refreshed only when `provider.routing_revision()` changes or once per batch/serial boundary **outside** `lock(&shared.jobs)`.
- In `MountedProvider::mounted_undo_identity`, skip `stable_undo_identity()` probes on mounts that are **not** referenced by the job? Wait: the persisted token `mounted-v1:<hash>` hashes all mounts so undo recovery detects mount-table changes across restarts — changing the hash format would break existing persisted undo entries unless carefully scoped!
- Instead, caching `validated_provider_identity` at job start + per routing revision (and caching `LocalProvider`'s `stable_undo_identity` or avoiding re-opening on every file) immediately cuts **2×N** full-mount-table probes down to **1 per job** (a **10,000×** reduction on a 5,000-file job!) while keeping the `mounted-v1:<hash>` wire format **100% byte-identical**!
- Also avoid computing `backup_ownership` in `run_item` when `policy` cannot overwrite (`ConflictPolicy::Fail | Skip | Rename`), and cache `capabilities_at(parent)` in a per-job `HashMap<VPath, Capabilities>` keyed by `(routing_revision, parent_vpath)`.

## 4. Proof-producing small-file fast copy + timestamp/attribute preservation (`helm-vfs/src/local_fast_copy.rs`, `local.rs`, `helm-ops/src/runner.rs`)

- Raise `SMALL_FILE_READ_WRITE_MAX_BYTES` on Windows to **256 KiB** (already measured safe in the existing code comment: +29% over `CopyFileExW` at 256 KiB!).
- Reuse a thread-local scratch `Vec<u8>` buffer instead of allocating a fresh `Vec` per file.
- Add `FastCopyOptions::require_proof: bool` (default `false`): when `true` and the file takes the local read+write path (or small-file proof path on all OSes), hash the in-memory bytes with BLAKE3 (matching `StagedFile`'s exact `MutationProof` format) and return `FastCopyReport { proof: Some(...), .. }`! That eliminates the fallback from `fast_copy` to `copy_bytes_generic` for all Undo-enabled ≤ 256 KiB files.
- Preserve `mtime` (and Windows read-only/hidden/archive attributes where appropriate, keeping staging removable on error) on the open staging handle before closing and renaming on both `windows_read_write` and streaming writes.
- Fix `macos_fast_copy` fallback to report `FastCopyMechanism::ReadWrite` (or `StreamingFallback`) instead of `FastCopyMechanism::CloneFile`.

## 5. Fast direct delete + Windows POSIX delete (`helm-platform`, `helm-vfs/src/local.rs`, `helm-ops/src/plan.rs`)

- Add `helm_platform::fs_no_follow::remove_file_fast(path: &Path) -> io::Result<()>` on Windows using `CreateFileW(DELETE, FILE_SHARE_READ|WRITE|DELETE, OPEN_EXISTING, FILE_FLAG_OPEN_REPARSE_POINT)` + `SetFileInformationByHandle(FileDispositionInfoEx, FILE_DISPOSITION_DELETE | FILE_DISPOSITION_POSIX_SEMANTICS)`, falling back to `DeleteFileW` if the filesystem refuses `FileDispositionInfoEx` (e.g., FAT32/exFAT/older SMB).
- In `delete_resolved`: for `DeleteMode::Single`, try `remove_file_fast` directly without a preceding `symlink_metadata` call; only inspect metadata if removal fails with `AccessDenied` / `IsADirectory` / directory-removal error (eliminates 1 full open/stat syscall per deleted file!).
- Keep `BoundRoot` fast-path on `LocalProvider`: avoid redundant `windows_root_identity` calls when a root handle is already held open with `FILE_SHARE_READ | FILE_SHARE_WRITE` (no `FILE_SHARE_DELETE`, which already prevents the root from being renamed/deleted on Windows!). Check `revalidate()` carefully so root-swap tests still pass 100%.
- Pass `stop: &dyn Fn() -> bool` into `scan_delete` so large recursive delete scans cancel immediately.

## 6. Eliminate quadratic traps

- **Watch patches (`helm-core/src/listing.rs`):** When removing or updating multiple names in `apply_patch_batch`, build a single `HashMap<&VfsName, EntryId>` once instead of scanning `columns.raw_names` linearly per event.
- **Linux Trash receipts (`helm-platform/src/trash/move_ops.rs`):** Build a `HashSet` of before-IDs and a `HashMap<&Path, Vec<...>>` of after-entries by original path once per group instead of scanning the full Trash inventory per item.
- **Windows Trash STA worker (`helm-platform/src/trash/windows.rs`):** Reuse one persistent STA worker thread (behind a channel) across `IFileOperation` groups instead of spawning and joining a new thread + `CoInitializeEx` per 64 items.
- **Single-pass `expand_move` (`helm-ops/src/plan.rs`):** Generate both copy/mkdir items and guarded post-order source removals in a single tree walk instead of scanning the source twice.
