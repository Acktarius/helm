# Design: Performance Phase 3 — Listing Floor, Find, ZIP Index & UI Latency

## 1. Listing pipeline (`helm-vfs/src/local.rs`, `local_write.rs`, `local_undo.rs`, `helm-core/src/session.rs`)
- **Windows `list_pool` bypass:** On Windows, `BulkDirReader` reads name, attributes, size, and mtime in bulk (`FileFullDirectoryInfo`). Running `read_dir.map(map).filter(listed)` inline when Windows bulk reading is active eliminates 135k channel sends/receives and worker-thread wakeups while keeping `liveness` Arc ownership identical on the returned stream. (Keep `list_pool` when tests explicitly request workers via `with_stat_workers` or on non-Windows platforms where `fs::read_dir` needs parallel `stat()`.)
- **Zero-alloc name filters:** `is_staging_name` checks `name.as_encoded_bytes().starts_with(STAGING_PREFIX.as_bytes())` on all platforms; `parse_internal_name` short-circuits immediately when the first encoded byte is not `b'.'`.
- **Chunked pump & adaptive batch size (`ListingSession`):**
  - `pump_loop` sends `Vec<helm_vfs::Result<DirEntry>>` chunks (up to `PUMP_CHUNK_SIZE = 256` entries per send, flushing immediately if the iterator stalls/ends or for the first batch) instead of 135k individual channel ops.
  - `batch_loop` starts with `batch_target = BATCH_SIZE` (1,024) for immediate first paint, and doubles `batch_target` up to `MAX_ADAPTIVE_BATCH_SIZE = 65_536` after each full landed batch, reducing 135k-entry `ListingTable::merge_into_view` calls from 133 to ~8 while preserving all trickle/idle/deadline semantics.

## 2. Find double-enumeration elimination (`apps/helm-cli/src/lib.rs`)
- In `run_find_with_output`, instead of opening a full pane on `first` (which starts a background `ListingSession` over the entire search root before `find.start` runs), open the workspace at an empty/cheap root (e.g. a temp/non-root or `open_workspace_for_find` using `MountTable::platform_local()` without enumerating `first`) and pass `args["roots"] = [{ "path": ... }]` explicitly to `find.start`.

## 3. Generation-keyed ZIP index & streaming local reads (`crates/helm-vfs/src/archive/zip.rs`)
- Store `index: Mutex<Option<CachedZipIndex>>` on `ZipInner`, keyed by `ArchiveStamp { size: u64, mtime: Option<i64> }` read from `parent.metadata(&archive_path)`.
- `CachedZipIndex` holds:
  - `dirs: HashMap<String, Vec<DirEntry>>` (direct children per directory key, already normalized and sorted)
  - `entries: HashMap<String, CachedMember>` (`Metadata`, `zip_index: Option<usize>`, `is_dir: bool`)
- `list()` and `metadata()` serve straight from the cached index (building it once per archive stamp via a seekable `BufReader<File>` when `parent.to_os_path` succeeds, falling back to `load_bytes` for non-local parent providers).
- `read()` checks the cached index first for `IsADirectory` / `NotFound` and member `zip_index`; for local parent archives (`to_os_path` succeeds) and unencrypted members, it opens the local `File` directly and streams decompression via a `ZipStreamReader` without loading the entire ZIP file into RAM (falling back to the existing `Cursor<Vec<u8>>` path for encrypted or non-local archives).
- Every mutating commit (`write`/`mkdir`/`delete`/`rename`) clears `self.inner.index`.

## 4. Desktop & TUI UI responsiveness
- **`apps/helm-desktop/src/events.rs`:** Extend `coalesce_job_updates` (renamed `coalesce_burst_events`) to also keep only the newest `Event::ListingUpdated { tab, .. }` per `tab` in each burst.
- **`apps/helm-desktop/frontend/src/panel/FilePanel.tsx`:** Replace the unconditional 150 ms `FILTER_DEBOUNCE_MS` delay with single-flight leading-edge dispatch + latest-wins trailing coalesce: the first keystroke dispatches immediately (`0 ms`), and any keystrokes typed while that commit is in flight coalesce into one trailing commit as soon as it resolves.
- **`apps/helm-tui/src/main.rs`:** Poll at `16 ms` while core events are arriving (or a listing/job is active) and `50 ms` when idle, instead of unconditional `100 ms` sleeps.
