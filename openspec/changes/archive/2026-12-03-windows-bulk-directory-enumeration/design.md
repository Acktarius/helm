## Context

See proposal.md for motivation. Today `LocalProvider::list_with_liveness` (`crates/helm-vfs/src/local.rs`) opens `std::fs::read_dir` eagerly, then maps each `fs::DirEntry` through `dir_entry_from_fs` on the `list_pool` workers and filters staging/internal names. On Windows, `DirEntry::metadata` costs no system call, so the cost is the enumeration itself. Cold-cache measurements on S:\archive (guest working sets emptied, modified list flushed, standby purged; host cache uncontrolled):

| Reader | Cold | Warm |
|---|---|---|
| helm-cli ls (std read_dir) | 5.7–7.6 s | 0.39 s |
| FindFirstFileExW basic, no large fetch | 6.4–8.2 s | 0.36 s |
| FindFirstFileExW basic + large fetch | 0.75–1.38 s | 0.38 s |
| GetFileInformationByHandleEx FileFullDirectoryInfo, 64 KiB | 0.96 s | 0.33 s |
| GetFileInformationByHandleEx FileFullDirectoryInfo, 1 MiB | 0.67 s | 0.25 s |

## Goals / Non-Goals

**Goals:** cold and warm Windows listing at the bulk-query floor, with byte-for-byte entry parity and no behavior change on other platforms.

**Non-Goals:** the desktop "Reading folder…" hold, row traffic during the hold, a persisted listing cache, recursive walkers that call `read_dir` directly (copy planning, quarantine scans), Unix enumeration.

## Decisions

- **D1 — By-handle bulk query, 1 MiB.** Open the directory with `CreateFileW(FILE_LIST_DIRECTORY, share read|write|delete, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS)` and call `GetFileInformationByHandleEx` with `FileFullDirectoryRestartInfo` first and `FileFullDirectoryInfo` after, until `ERROR_NO_MORE_FILES`. Buffer: 1 MiB, 8-byte aligned (`Vec<u64>`), allocated per listing and freed when the stream ends or is dropped. Chosen by the user over `FindFirstFileExW` + large fetch (simpler, but 1.1–2× slower cold and one record copied per call). `NtQueryDirectoryFile` would be equivalent but needs ntdll bindings the workspace does not have.
- **D2 — Fallback on refusal.** If the *first* query fails with `ERROR_INVALID_PARAMETER`, `ERROR_NOT_SUPPORTED` or `ERROR_INVALID_FUNCTION`, the provider lists that directory with `std::fs::read_dir` (today's path). A failure on a later query is a stream error item, exactly like a mid-enumeration `read_dir` error. The classification is a pure function so it is unit-testable without an exotic filesystem.
- **D3 — Placement.** `helm-platform` owns the reader (`dir_enum` module, `#[cfg(windows)]`, the only `unsafe`): an iterator of `io::Result<RawDirEntry>` where `RawDirEntry { name: OsString, attributes: u32, reparse_tag: u32, size: u64, last_write: i64 /* FILETIME ticks */ }`, skipping `.` and `..`, with a crate-visible query counter and a constructor taking a buffer size so tests can force many queries. `helm-vfs` maps records to `DirEntry`.
- **D4 — Classification parity.** `reparse_tag` is the record's `EaSize` field when `FILE_ATTRIBUTE_REPARSE_POINT` is set (documented for FILE_FULL_DIR_INFORMATION; the same value `FindFirstFile` exposes as `dwReserved0`, which std uses). Symlink ⇔ reparse point and the tag's name-surrogate bit (`0x2000_0000`) — std's `FileType::is_symlink` rule — with target kind via `fs::metadata(path)` exactly as `classify_file_type` does today; otherwise directory ⇔ `FILE_ATTRIBUTE_DIRECTORY`. Hidden ⇔ `FILE_ATTRIBUTE_HIDDEN`. Size = `EndOfFile`. Modification time converts FILETIME through `SystemTime` and then the existing `mtime_secs` rule (whole seconds since the Unix epoch, `None` before it). The parity test compares both paths on one fixture instead of trusting this reasoning.
- **D5 — Unchanged shell.** The open stays eager (a bad path errors from `list`), the record source feeds the same `parallel_map` + staging/internal-name filter, and `max_workers == Some(0)` still maps inline. Liveness and cancellation tests therefore keep their meaning; dropping the stream closes the handle.

## Risks / Trade-offs

- [A filesystem misreports the reparse tag or attributes] → parity test on NTFS fixtures with symlinks and a junction; fallback for refusing filesystems; other filesystems keep their own semantics via the same Win32 contract std relies on.
- [1 MiB per concurrent listing] → bounded by concurrent listings (two panes plus Find workers); freed at end of stream.
- [Cold numbers depend on host cache] → evidence states guest-level eviction only and reports raw runs.
- [Unsafe parsing of variable-length records] → bounds-checked offsets (`NextEntryOffset`, `FileNameLength`) against the filled length; malformed record → `InvalidData` stream error, never a panic (P4).

## Migration Plan

No data or API migration. Rollback is reverting the commit; the fallback path is today's code.
