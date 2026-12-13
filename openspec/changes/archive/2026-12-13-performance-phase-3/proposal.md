# Proposal: Performance Phase 3 — Listing Floor, Find, ZIP Index & UI Latency

## Why

With Phases 1 and 2 done, Helm now beats `robocopy` on large same-drive (+44%) and cross-drive (+27%) copies, beats native `File.Move` on engine moves, and scans 10,000 subfolders in 832 ms (15.7× faster). Four major gaps remain in listing, find, ZIP archives, and interactive UI latency:

1. **Listing (`S:\archive`, 135,318 entries):** Helm takes **746–809 ms** when raw Win32 `FileFullDirectoryInfo` takes **325 ms** — ~430 ms is post-read overhead: Windows `BulkDirReader` (already metadata-complete) still pushes 135k items through `list_pool` worker threads, `is_staging_name` calls `to_string_lossy()` per entry on Windows, and `ListingSession` sends 135k individual items over its channel and runs 133 `splice_sorted` merges at a fixed 1,024-entry batch size.
2. **Find (`helm-cli find --root S:\archive`):** Takes **1,456 ms** vs `fd`'s **784 ms** (1.86× slower) because `run_find_with_output` opens the workspace directly at the search root (enumerating all 135k entries once) and then `find.start` walks the exact same root a second time.
3. **ZIP archive provider (`ZipArchiveProvider`):** Every `list()`, `metadata()`, and `read()` reads the entire ZIP archive into a fresh `Vec<u8>` and re-parses the central directory from scratch.
4. **Desktop & TUI perceived speed:** Desktop delays every quick-filter keystroke by 150 ms and only coalesces `JobUpdated` (not `ListingUpdated`), while TUI sleeps up to 100 ms in `event::poll` even while core listing/job events are arriving.

## What Changes

1. **Zero-overhead Windows bulk listing & zero-alloc staging checks:** Bypass `list_pool` in `LocalProvider::list_with_liveness` when Windows `BulkDirReader` provides complete metadata inline, and use `OsStr::as_encoded_bytes()` in `is_staging_name` and fast `.`-prefix short-circuiting in `parse_internal_name`.
2. **Chunked pump & adaptive batch merges in `ListingSession`:** Batch `pump_loop` channel sends in chunks (up to 512 entries per send) and grow `batch_loop` batch target adaptively (`1024 → 2048 → 4096 → ... → 65536`) after the first fast-paint batch, slashing `splice_sorted` moves from 133 to ~8 on 135k-entry directories while keeping first paint instant.
3. **Eliminate `helm-cli find` root double-enumeration:** Open the CLI workspace without triggering a redundant pane listing of the search root, and pass `roots` explicitly to `find.start`, cutting `helm-cli find` runtime by >2× to beat `fd`.
4. **Generation-keyed ZIP central-directory index & streaming local reads:** Cache parsed directory listings and member index/metadata in `ZipArchiveProvider` keyed by parent archive `(size, mtime)` (invalidated on mutation), and read local unencrypted ZIP members directly via seekable `File` instead of loading the entire ZIP into RAM.
5. **Desktop & TUI UI latency fixes:** Coalesce `ListingUpdated` per tab alongside `JobUpdated` in `apps/helm-desktop/src/events.rs`, replace the 150 ms desktop quick-filter delay in `FilePanel.tsx` with immediate first-keystroke single-flight + latest-wins trailing commit, and shorten `helm-tui` poll cadence during active core events.

## Impact

- Crates/apps touched: `helm-platform`, `helm-vcs`, `helm-vfs`, `helm-core`, `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`.
- Public `helm-api` wire shapes remain unchanged.
- All listing, sort/filter equivalence, archive mutation/encryption, find, VCS discovery, and UI tests remain green.

## E2E verification

- End-to-end headless CLI (`helm-cli`) release benchmarks verified on real NTFS volumes (`S:\archive` 135,318 top-level / 261,320 recursive entries, 10,000-subfolder space usage, 1,000-file ZIP unpack, and 100,000-file `bench --small-files --check`):
  - `ls S:\archive --len 50`: **499.5 ms** median (7.19× faster than `cmd dir /b`, 9.06× faster than `fd -d 1`; empty dir 123.6 ms vs 378.3 ms).
  - `find --root S:\archive --name '*999*'`: **671.0 ms** median (1.95× faster than baseline, 1.32× faster than `fd`, 1.63× faster than `rg --files`).
  - `bench --space-usage` wide: **640.6 ms** (11.49× faster than baseline).
  - `unpack` (1,000 files, 20 MiB): **4,334 ms** Deflate / **5,058 ms** Stored (1.76× / 1.59× faster than baseline).
  - `bench --small-files --check`: **PASS** at **925.2 files/s** (+31% over 705 floor).
- Desktop quick-filter orchestration verified via Vitest (`FilePanel.quickFilter.orchestration.test.ts`, `filePanelQuickFilterWiringAudit.test.ts`, `paneEscape.test.ts`: 24/24 passed).

## Decision record

No ADR — non-architectural change (internal performance optimizations preserving all public wire contracts, durability invariants, and user-visible semantics; architectural Phase 4 work will carry dedicated ADRs).
