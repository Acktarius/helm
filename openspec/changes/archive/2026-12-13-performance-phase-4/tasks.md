# Tasks: Performance Phase 4

## 1. ADRs & OpenSpec
- [x] 1.1 Write ADR-0195 (shared/exclusive local mutation lock) and ADR-0196 (opt-in NTFS MFT scanner) and register both in `docs/adr/README.md`.

## 2. Shared/exclusive local mutation lock & leaf fast paths
- [x] 2.1 Implement shared/exclusive `namespace_lock` (`LockFileEx` on Windows, `flock` on Unix) with zero-syscall in-process reader ref-counting and contention callbacks in `crates/helm-platform/src/namespace_lock.rs` and `crates/helm-vfs/src/local.rs`.
- [x] 2.2 Switch leaf mutations (`fast_copy` publish, `write` publish, `delete(Single)`, `delete(EmptyDirectory)`, `mkdir`, `discard_incomplete`) to shared lock, remove thrown-away `bind_root()` in leaf `delete`, cache fixed Windows drive-root `BoundRoot` identities, use `GetFileAttributesW` in `strong_path_geometry`, and raise `MAX_BATCH_ITEMS` to `1024`.

## 3. Parallel random-access local ZIP unpack
- [x] 3.1 Enable parallel `item_width` + worker-local cached seekable `ZipArchive<BufReader<File>>` extraction (`LocalZipUnpackIndex`, `LocalZipUnpackWorker`, `DirectZipMember`) in `crates/helm-vfs/src/archive/zip.rs`, `crates/helm-ops/src/engine_unpack.rs`, and `crates/helm-ops/src/unpack.rs` for eligible local `.zip` archives, keeping sequential fallback for streaming/duplicate-name/non-ZIP archives.

## 4. Compact `ListingTable` string storage
- [x] 4.1 Store `display_names` and `casefolded` as `Option<Box<str>>` in `crates/helm-core/src/listing.rs` to eliminate ~200,000 allocations per 100k listing.

## 5. Opt-in elevated NTFS MFT/USN volume scanner
- [x] 5.1 Add `crates/helm-platform/src/ntfs_mft.rs` (`FSCTL_GET_NTFS_VOLUME_DATA` + `FSCTL_ENUM_USN_DATA` with clean unprivileged fallback) gated behind opt-in `HELM_NTFS_MFT_SCAN=1` (documented in `.env.example` and ADR-0196).

## 6. Verification & Final Full Scorecard
- [x] 6.1 Run unit & integration tests across `helm-platform`, `helm-vfs`, `helm-ops`, `helm-core` + `cargo fmt --check` + `cargo clippy --all-targets -- -D warnings`.
- [x] 6.2 Rebuild release `helm-cli`, run full head-to-head scorecard against best tools across all 9 operations, update `docs/performance-plan.md`, archive `performance-phase-4`, and commit locally.
