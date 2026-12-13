# Design: Performance Phase 4

## 1. Shared/exclusive local mutation lock (ADR-0195)
- `helm_platform::namespace_lock`:
  - `acquire(on_contention)` (exclusive) and `acquire_shared(on_contention)` (shared).
  - Windows: per-user lock file (`%LOCALAPPDATA%\helm\local-namespace-v1.lock`, fallback `%TEMP%`) opened once per process (`OnceLock<File>`) and locked with `LockFileEx(LOCKFILE_FAIL_IMMEDIATELY)` first (calling `on_contention` on `ERROR_LOCK_VIOLATION` before blocking `LockFileEx`).
  - In-process reader-writer coordinator: tracks active in-process readers (`readers: usize`) and writers (`writer: bool`) under a `Mutex` + `Condvar`. Shared acquirers increment `readers`; only `0 → 1` calls OS `LockFileEx(shared)` / `flock(LOCK_SH)` and only `1 → 0` calls `UnlockFileEx` / `flock(LOCK_UN)`. Exclusive acquirers wait for `readers == 0 && !writer` (firing `on_contention` if waiting), then take OS `LockFileEx(EXCLUSIVE)` / `flock(LOCK_EX)`.
  - Preserves exact dead-process release semantics (kernel releases file locks on process termination) and every existing contention test.

## 2. Parallel random-access local ZIP unpack
- Before batching `JobRequest::Unpack`, `engine_unpack` checks whether the source archive is a local `.zip` file whose planned member paths are unique (no duplicate normalized paths in the plan) and non-encrypted (or password supplied).
- Eligible ZIP jobs return `provider.parallel_items()` from `item_width`, enabling `helm-ops` to batch up to `MAX_BATCH_ITEMS` (1024) members into parallel worker dispatch with 1 batch journal commit instead of 1 per file.
- Each worker uses a thread-local cached `(PathBuf, zip::ZipArchive<BufReader<File>>)` keyed by canonical archive path + `(size, mtime)` to read and decompress its member by central-directory name/index with zero per-member archive opens and zero lock contention.

## 3. Compact `ListingTable` string columns
- `Columns::display_names: Vec<Option<Box<str>>>` and `Columns::casefolded: Vec<Option<Box<str>>>`.
- `display_name(i)` borrows `raw_names[i].as_os_str().to_str()` when `display_names[i]` is `None`; `casefolded_name(i)` borrows `display_name(i)` when `casefolded[i]` is `None`.
- Saves ~200,000 allocations on 100k lowercase ASCII entries while remaining 100% lossless for non-UTF-8 and uppercase/Unicode filenames.

## 4. Opt-in NTFS MFT/USN scanner (ADR-0196)
- `[performance] ntfs_mft_scan = false` in `helm-core` settings (default `false`, backward-compatible TOML).
- `crates/helm-platform/src/ntfs_mft.rs` probes volume root, issues `FSCTL_GET_NTFS_VOLUME_DATA` + `FSCTL_ENUM_USN_DATA` when elevated, and returns `Err(PermissionDenied | Unsupported)` immediately on unprivileged/non-NTFS volumes so callers fall back cleanly to the parallel walker.
