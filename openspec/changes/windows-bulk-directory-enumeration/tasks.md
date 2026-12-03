## 1. Bulk directory reader (helm-platform)

- [x] 1.1 Add `helm_platform::dir_enum` (Windows only): open a directory handle, query `FileFullDirectoryRestartInfo`/`FileFullDirectoryInfo` into a 1 MiB aligned buffer, yield `RawDirEntry` records (name, attributes, reparse tag from `EaSize` for reparse points, `EndOfFile`, last-write FILETIME), skip `.`/`..`, bounds-check every record, count queries, and accept a buffer size for tests. Verify with `cargo test -p helm-platform --lib dir_enum`: empty dir, 5,000 entries within one query per 256 entries (+1) with the production buffer in an OS temp dir, a regular-file path failing at open with not-a-directory, the same entries over many queries with a 4 KiB buffer, Unicode and >200-char names, the reparse tag taken from `EaSize` only for reparse points, and not-found on open.
- [x] 1.2 Add the pure first-query refusal classifier (`ERROR_INVALID_PARAMETER`, `ERROR_NOT_SUPPORTED`, `ERROR_INVALID_FUNCTION` → fallback; access denied and others → error) and verify its unit test in the same `dir_enum` test module.

## 2. Local provider wiring (helm-vfs)

- [x] 2.1 Map `RawDirEntry` to `DirEntry` in `crates/helm-vfs/src/local.rs` with the design D4 rules and wire it into `list_with_liveness` on Windows (eager open, same `parallel_map`, same staging/internal filter, `max_workers == Some(0)` inline), falling back to `std::fs::read_dir` when the classifier says so. Verify with a new Windows parity test that lists one fixture through both paths (files, dirs, hidden, file symlink, dir symlink, broken symlink, junction, Unicode/long names, enough entries for several 4 KiB-buffer queries) and asserts identical name/type/target/hidden/size/mtime sets, plus a not-found test, via `cargo test -p helm-vfs --lib local`.
- [x] 2.2 Keep existing provider contracts green: `cargo test -p helm-vfs` (liveness/cancellation, long paths, hostile names, staging filter) and `cargo test -p helm-core --lib listing` pass; `cargo clippy -p helm-platform -p helm-vfs --all-targets -- -D warnings` is clean.

## 3. Product evidence

- [x] 3.1 Product loop: release `helm-cli ls S:\archive --len 10` on the branch returns 135,318 entries with the seven folders first, and a full listing manifest (name, size, mtime) matches the master build's; record the result in the change's evidence.
- [x] 3.2 Record cold and warm timings of `S:\archive` for the master and branch `helm-cli` builds with the elevated eviction script (guest-level eviction, host cache stated as uncontrolled) in `docs/reports/windows-bulk-enumeration-2026-12-03/README.md`, together with warm `helm-cli` timings (the desktop measurement is deferred: a branch desktop build did not fit the S: disk budget, and the desktop shares this provider path unchanged).
