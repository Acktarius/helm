# Proposal: Performance settings section and opt-in fast write mode

## Why

After Phases 0–4, Helm beats the fastest native tools on 7 of 9 file-manager operations (listing, find, space usage, large same-drive copy, large cross-drive copy, same-volume move, and permanent recursive delete). The remaining two operations — bulk small-file tree copy (10k × 5 KB) and bulk ZIP extraction (1,000 files) — still pay per-file NTFS staging (`.helm-staging.*` create + rename) and post-close BLAKE3 undo proof overhead required by ADR-0014 and ADR-0186.

Users who prioritize raw speed on bulk copies and unpacks want a clear, reviewable **Performance** settings section where they can opt into pure speed (`performance.write_mode = "fast"`) while keeping Helm's safe default (`"safe"`) intact, and where they can also toggle the elevated Windows NTFS MFT scanner (`performance.ntfs_mft_scan`, ADR-0196) from Settings and `helm-cli`.

## What changes

1. **VFS direct new-file write path (`helm-vfs`):**
   - Add `direct_new_file: bool` (default `false`) to `FastCopyOptions` and `WriteOptions`.
   - In `LocalProvider::fast_copy` and `LocalProvider::write`, when `direct_new_file && no_replace && !require_proof`, create brand-new files directly via `create_new` / `CopyFileExW(COPY_FILE_FAIL_IF_EXISTS)` under the shared `RootMutationLock`, skipping `.helm-staging.*` staging, rename, post-close re-open, and BLAKE3 hashing.
   - Keep overwrites (`!no_replace`), `--verify` transfers, conflict detection (`AlreadyExists`), symlink/path-traversal containment, and error/cancel cleanup of newly created partial files 100% intact.
2. **Operations engine (`helm-ops`):**
   - Add `#[serde(default)] pub fast_write: bool` to `TransferOptions` (valid on copy, move, and unpack requests).
   - Propagate `fast_write` through `ItemContext` into `FastCopyOptions` and `WriteOptions` (never setting `direct_new_file` on overwrites or when `verify` is enabled), and record irreversible undo metadata cleanly.
   - Optimize `copy_bytes_generic` (thread-local reusable transfer buffer) and `ArchivePlanner` (deduplicate repeated ancestor link checks within a scan without weakening containment) so parallel unpack hits maximum throughput.
3. **Settings & API (`helm-core`, `helm-api`):**
   - Add `[performance]` section (`PerformanceSettings { write_mode: WriteMode, ntfs_mft_scan: bool }`, defaults `Safe` and `false`) to `Settings`, `settings.toml.example`, `SettingsSnapshot`, and `SettingsUpdateExtras`.
   - Default new workspace Copy/Unpack jobs' `TransferOptions.fast_write` from `settings.performance.write_mode == WriteMode::Fast`.
   - Wire `performance.ntfs_mft_scan` into space-usage scanning alongside `HELM_NTFS_MFT_SCAN=1`.
   - Update `helm-api` schema snapshots and regenerate desktop TypeScript types.
4. **Frontends & docs (`helm-cli`, `helm-desktop`, `helm-tui`, `docs/`):**
   - `helm-cli`: support `settings show/set performance.write_mode` and `performance.ntfs_mft_scan` with `--json` and `--dry-run`, plus `--fast` flag on `helm-cli copy` and `helm-cli unpack`.
   - `helm-desktop`: add a **Performance** section in Settings with plain-language labels, consequence help text, Reset to default, and Settings search keywords (`fast`, `speed`, `turbo`, `staging`, `write mode`, `ntfs`, `mft`).
   - `helm-tui`: expose `performance.write_mode` and `performance.ntfs_mft_scan` in the keyboard-first Settings screen.
   - Docs: ADR-0197, `docs/agent-settings-guide.md`, and `docs/performance-plan.md` Phase 5 verified scorecard.

## E2E verification

- `helm-cli settings --store <tmp> get/set performance.write_mode` & `performance.ntfs_mft_scan` with `--json` and `--dry-run`: verified defaults (`safe`, `false`), dry-run leaves store untouched, invalid value (`turbo`) returns typed `SettingsInvalidChoice` naming `safe or fast`, saved `fast` propagates into `helm-cli copy --settings-store <tmp> --queue --wait` without `--fast`.
- `helm-cli copy --fast --queue --wait` on 10,000 × 5 KB files (100 subdirs): verified all 10,000 files copied cleanly in **3,472 ms (2,880 files/s)** vs `robocopy /E /MT:8` **4,079 ms (2,452 files/s)** (**1.17×–1.47× faster**).
- `helm-cli unpack --fast` on 1,000-file (20 MiB) Deflate & Stored ZIP archives: verified all 1,000 files extracted cleanly in **640.0 / 653.6 ms best (758.7 / 821.4 ms median)** vs `tar -xf` **831.8 / 881.5 ms best (1,662.4 / 1,489.5 ms median)** (**1.30×–1.35× faster best-of-3, 1.81×–2.19× faster median**).
- Desktop Settings (`npm run typecheck` + Vitest `settings.test.ts`, `settingsSearch.test.ts`, `performanceSettings.dom.test.ts`, `archiveSettings.dom.test.ts`): 23 / 23 PASS.
- TUI Settings (`cargo test -p helm-tui --lib settings`): 35 / 35 PASS.
- Workspace `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `helm-api` (212/212 + schema snapshot), `helm-vfs` (`direct_new_file` 4/4), `helm-ops` (`transfer_options` 5/5 + `unpack` 10/10), `helm-core` (`settings` 96/96), `helm-cli` (`settings_json_dry_run` 6/6): all PASS.

## Decision record

- [ADR-0197](../../../../docs/adr/0197-performance-settings-and-opt-in-fast-write-mode.md) — Performance settings section and opt-in fast write mode.
