# Tasks: Performance settings and opt-in fast write mode

- [x] Write ADR-0197 and register in `docs/adr/README.md`
- [x] Create OpenSpec change `performance-settings-fast-mode`
- [x] Add `direct_new_file` to `FastCopyOptions` and `WriteOptions` in `helm-vfs` and implement `LocalDirectWriteSink` + direct `fast_copy_local` with unit tests
- [x] Add `fast_write` to `TransferOptions` / `ItemContext` in `helm-ops`, wire Copy & Unpack, reuse `copy_bytes_generic` buffer, deduplicate `ArchivePlanner` ancestor checks, zero-reparse parallel ZIP worker, add unit/integration tests
- [x] Add `[performance]` settings (`write_mode`, `ntfs_mft_scan`) to `helm-core`, `settings.toml.example`, workspace job submission, and space-usage MFT gate
- [x] Add performance settings fields to `helm-api`, update `insta` schema snapshots, and regenerate `apps/helm-desktop/frontend/src/generated/api.ts`
- [x] Wire `helm-cli` (`settings show/set`, `--json`, `--dry-run`, `copy --fast`, `unpack --fast`) and CLI tests
- [x] Add `PerformanceSettingsSection.tsx`, `SettingsOverlay.tsx`, `settingsSearch.ts`, and Vitest tests in `helm-desktop`
- [x] Add Performance settings rows, `0 Reset to default`, and tests in `helm-tui`
- [x] Update `docs/agent-settings-guide.md`
- [x] Run `cargo fmt --check`, workspace `cargo clippy --all-targets -- -D warnings`, crate tests, desktop frontend typecheck + Vitest, and release build of `helm-cli`
- [x] Run Final 9/9 Head-to-Head Benchmark Scorecard (`safe` vs `fast` vs best native tools) and record in `docs/performance-plan.md`
- [x] Archive OpenSpec change and commit locally
