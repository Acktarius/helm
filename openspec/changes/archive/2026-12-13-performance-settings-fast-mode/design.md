# Design: Performance settings and opt-in fast write mode

## Architecture

### 1. Direct new-file writes (`helm-vfs`)

- `WriteOptions.direct_new_file: bool` (default `false`) and `FastCopyOptions.direct_new_file: bool` (default `false`).
- Guardrail enforced inside `LocalProvider` itself (defense in depth — even if a caller mis-sets flags):
  - Direct creation is **only** taken when `opts.direct_new_file && opts.no_replace && !opts.require_proof`.
  - Any overwrite (`!opts.no_replace`) or proof-requiring write (`opts.require_proof`) falls straight through to `StagedFile` / staged `fast_copy`.
- **`LocalDirectWriteSink` (`crates/helm-vfs/src/local_write.rs`):**
  - On `create`: acquires shared `RootMutationLock` briefly to check `bound_root.revalidate()` and `!is_owned_internal_path(&dest)`, then calls `fs::File::create_new(&dest)`.
  - If `create_new` fails with `AlreadyExists`, returns `VfsError::AlreadyExists` immediately (touching nothing on disk!). On Windows/Unix if `dest` is a directory, maps to `VfsError::AlreadyExists` (under `no_replace`), matching `StagedFile`'s publish contract.
  - `write_chunk` writes directly to `file` with zero hashing.
  - `finish` / `finish_with_proof` flushes and closes `file` and returns `Ok(WritePublication { proof: None })` (zero rename, zero post-close open, zero BLAKE3).
  - `abandon` / `Drop` (when not finished) closes `file` and removes the partial `dest` that this handle created.
  - `check_staged` returns `VfsError::Unsupported` (callers never enable `direct_new_file` when `verify` is active).
- **Direct `fast_copy_local` (`crates/helm-vfs/src/local_fast_copy.rs`):**
  - Under shared `RootMutationLock` + `bound_root.revalidate()` + `!is_owned_internal_path(dest_os)`:
    - Small Windows local files (≤ 64 KiB): read source into reusable thread-local buffer, `File::create_new(dest_os)`, `write_all`, `set_modified(mtime)`, close. If `create_new` fails with `AlreadyExists` (or `dest_os` is a dir), return `VfsError::AlreadyExists` without deleting `dest_os`. If write/cancel fails after creation, remove `dest_os`.
    - Larger Windows files: `CopyFileExW(source_os, dest_os, COPY_FILE_FAIL_IF_EXISTS)` directly (maps `ERROR_FILE_EXISTS`/`ERROR_ALREADY_EXISTS` to `VfsError::AlreadyExists` without deleting `dest_os`; Windows deletes the partial file itself on cancel/error).
    - Linux: `File::create_new(dest_os)` + `try_ficlone` or `copy_file_range` loop; cleanup `dest_os` on error/cancel after creation.
    - macOS: `clonefile(source_os, dest_os, 0)` (which fails with `EEXIST` if `dest_os` exists!) or `File::create_new(dest_os)` + segmented copy; cleanup `dest_os` on error/cancel after creation.

### 2. Operations engine (`helm-ops`)

- `TransferOptions`: add `#[serde(default)] pub fast_write: bool`.
- `validate_transfer_options`: permit `TransferOptions { filter: None, verify: false, speed_limit: None, fast_write: true }` on `JobRequest::Unpack` in addition to `Copy`/`Move`.
- `ItemContext`: add `pub fast_write: bool`.
- In `runner.rs`:
  - `copy_bytes_evidenced`: passes `direct_new_file: ctx.fast_write && no_replace && verify.is_none()` and `require_proof: !ctx.fast_write && ctx.require_copy_proof` to `FastCopyOptions`.
  - `copy_bytes_generic`: passes `direct_new_file: ctx.fast_write && no_replace && verify.is_none()` and `require_proof: !ctx.fast_write` to `WriteOptions`; sets `RetryProof::Unknown` when `direct_new_file` is true; reuses a thread-local `Vec<u8>` buffer instead of allocating `CHUNK` per file.
  - `published_mutation`: when `proof` is `None` and `ctx.fast_write`, records `ItemMutation::Irreversible { reason: "fast write mode skips per-file undo proofs" }`.
- In `unpack.rs`:
  - Cache already-verified non-symlink ancestor directories inside `ArchivePlanner` (`verified_ancestors: HashSet<VPath>`) so planning 1,000 files in 20 folders checks each ancestor once during scan instead of 1,000 times, while keeping full per-item validation intact at execution time.

### 3. Settings contract (`helm-core`, `helm-api`, `helm-cli`, `helm-desktop`, `helm-tui`)

- `helm_core::settings::WriteMode`: `Safe` (default, serialized `"safe"`) | `Fast` (serialized `"fast"`).
- `helm_core::settings::PerformanceSettings`: `{ write_mode: WriteMode, ntfs_mft_scan: bool }` (`#[serde(default)]`).
- Added to `Settings` as `#[serde(default)] pub performance: PerformanceSettings`, and documented in `crates/helm-core/settings.toml.example`.
- `helm_api`: add `WriteMode` (`Safe` | `Fast`), `performance_write_mode` & `performance_ntfs_mft_scan` (or structured `performance` matching existing API conventions — inspect `SettingsSnapshot` and `SettingsUpdateExtras` in `crates/helm-api/src/lib.rs` to match exact field style).
- `helm-cli`:
  - `settings show` / `settings set performance.write_mode safe|fast` and `performance.ntfs_mft_scan true|false` (with `--json` and `--dry-run`).
  - `helm-cli copy --fast` and `helm-cli unpack --fast` one-shot flag overriding `TransferOptions.fast_write = true`.
- `helm-desktop`: `PerformanceSettingsSection.tsx` inside `SettingsOverlay.tsx` + `settingsSearch.ts` entries with plain-language copy, consequence explanation, Reset to default button, and search keywords (`fast`, `speed`, `turbo`, `staging`, `write mode`, `ntfs`, `mft`).
- `helm-tui`: Performance section rows in `apps/helm-tui/src/settings.rs`.
- `docs/agent-settings-guide.md`: document both settings with CLI `--json` and `--dry-run` examples.
