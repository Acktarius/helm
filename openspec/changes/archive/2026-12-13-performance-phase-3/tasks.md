# Tasks: Performance Phase 3 — Listing Floor, Find, ZIP Index & UI Latency

## 1. Listing pipeline (VFS + Core + VCS)
- [x] 1.1 Use `as_encoded_bytes()` in `is_staging_name` (`local_write.rs`), fast `b'.'` short-circuit in `parse_internal_name` (`local_undo.rs`), integer-math `filetime_secs` (`local.rs`), UTF-16 `.`/`..` skip in `BulkDirReader` (`dir_enum.rs`), and bypass `list_pool` for metadata-complete Windows `BulkDirReader` listings in `LocalProvider::list_with_liveness` (`local.rs`).
- [x] 1.2 Add `BulkDirReader::next_batch` + `ListingStream::from_chunks` and a bounded reusable-buffer chunk pipeline in `ListingSession::pump_loop` / `batch_loop` (`session.rs`), plus `Columns::reserve` and ASCII `fast_casefold` (`listing.rs`), while keeping first-paint, trickle, idle, and deadline tests green.
- [x] 1.3 Add pure-Rust `has_git_ancestor` pre-check in `helm_vcs::discover_optional` (`crates/helm-vcs/src/lib.rs`) so non-Git folders never spawn `git.exe` (~250 ms saved per listing).

## 2. Find & ZIP archive performance
- [x] 2.1 Eliminate root double-enumeration in `apps/helm-cli/src/lib.rs` (`open_workspace_at_with_settings` + `open_workspace_for_find` using `IdleEmptyProvider`), simplify simple globs (`*`, `*lit*`, `*lit`, `lit*`) in `name_filter.rs`, and batch `shared.scanned` updates in `find/engine.rs`.
- [x] 2.2 Add a generation-keyed central-directory index and direct local streaming `read()` in `crates/helm-vfs/src/archive/zip.rs` (invalidated on mutations), plus unit tests verifying cache hit, stamp invalidation, and streaming reads.

## 3. Desktop & TUI perceived latency
- [x] 3.1 Coalesce `Event::ListingUpdated` per tab alongside `Event::JobUpdated` in `apps/helm-desktop/src/events.rs` with unit tests.
- [x] 3.2 Replace the 150 ms quick-filter debounce in `apps/helm-desktop/frontend/src/panel/FilePanel.tsx` with immediate first-keystroke single-flight + latest-wins trailing commit.
- [x] 3.3 Use responsive polling in `apps/helm-tui/src/main.rs` (16 ms active / 50 ms idle instead of 100 ms).

## 4. Verification & Full Helm-vs-Best-Tools Scorecard
- [x] 4.1 Run tests & Clippy across `helm-platform`, `helm-vcs`, `helm-vfs`, `helm-core`, `helm-cli`, `helm-desktop`, `helm-tui`, plus frontend unit tests.
- [x] 4.2 Build release `helm-cli` and run a full head-to-head benchmark report against best OS/CLI tools (`dir /b`, `fd`, `rg`, `tar`, `robocopy /E /MT:8`, `cmd rmdir /s /q`, native `File.Move`); update `docs/performance-plan.md`, archive, and commit.
