## Why

Phase 0 proved the workspace and the core → API path with fakes; nothing yet
touches a real disk, and the listing engine is a Phase-0 placeholder (full
materialize + fixed sort). Phase 1 builds the performance-critical heart of
Helm — finalized VFS trait, real local-disk provider, and a listing engine
that meets the founding performance budgets — entirely headless, so every
later phase (UI, operations, archives, remote) stands on proven ground.

## What Changes

- Finalize the `VfsProvider` contract: `OsString`-backed `VfsName` entry
  names (exact round-trip, lossy display), `VPath` with non-UTF-8 segments
  and `from_os_path`, a `MountTable` resolving path prefixes to providers
  (local mount only for now), expanded `Metadata` (file type, symlink
  target kind, hidden flag), channel-backed cancellable `WatchStream`.
  **BREAKING** for `DirEntry`/`Metadata` consumers (all in-workspace).
- New local disk provider (`helm_vfs::local`): streaming `read_dir`
  enumeration, symlink-aware metadata, `notify`-based per-directory watch,
  Windows long paths, hostile-filename support on all three OSes.
- Rebuild the listing engine as a columnar table with stable entry IDs and
  permutation-index views: incremental sort (name/ext/size/mtime, stable,
  dirs-first, natural, case-insensitive), case-insensitive substring
  filter with incremental narrowing, streaming enumeration sessions with
  partial results, watch-driven in-place patching with debounce, and a
  generation counter on windowed queries.
- `helm-api` v1 (**BREAKING**, snapshot bump): `Row` gains
  `is_symlink`/`is_hidden`, `WindowResult` gains `generation`, new
  `SetSort`/`SetFilter` commands and `ListingUpdated` event.
- `helm-cli` grows `sort`, `filter`, `watch`, and `bench` subcommands and
  `ls` gains a real local-disk mode.
- Budgets calibrated and enforced: Criterion + `helm-cli bench --check`
  gate in CI at budget × `HELM_BENCH_MULTIPLIER`; strict numbers verified
  on reference hardware; mutation-testing baseline for
  `helm-core`/`helm-vfs`.

## Capabilities

### New Capabilities

- `local-provider`: local disk `VfsProvider` — enumeration, metadata,
  watch, symlink handling, hostile filenames, long paths, on Linux,
  Windows, and macOS.

### Modified Capabilities

- `vfs-provider`: entry names become `VfsName` (`OsString`-backed); `VPath`
  supports non-UTF-8 segments and OS-path construction; `MountTable`
  resolution requirement added; `Metadata` gains file type / symlink
  target / hidden; `WatchStream` becomes channel-backed with cancellation.
- `listing-engine`: columnar storage with stable entry IDs; incremental
  sort and filter requirements; streaming enumeration sessions; watch
  patching with debounce; generation-counted windows.
- `frontend-api`: v1 payload shapes (`Row` symlink/hidden flags,
  `WindowResult.generation`), `SetSort`/`SetFilter` commands,
  `ListingUpdated` event, explicit snapshot bump.
- `helm-cli-ls`: real local-disk `ls` plus `sort`, `filter`, `watch`,
  `bench` subcommands; fixture mode retained behind `dev-fixtures`.
- `fake-vfs-harness`: `VfsName` entry names, scripted watch streams,
  hostile-filename fixture library with per-OS applicability.
- `ci-reliability`: benchmark budget gate (budget × runner multiplier) as
  a hard CI failure; real-FS hostile-fixture matrix; mutation-testing
  baseline procedure.

## Impact

- Crates: `helm-vfs` (largest change), `helm-core` (engine rewrite),
  `helm-api` (v1 types + snapshot), `helm-testkit` (FakeVfs upgrade,
  fixtures), `apps/helm-cli` (new subcommands). `helm-platform` untouched;
  `helm-ops` gained one test only — its `Debug` derive was the crate's sole
  uncovered line and the ≥ 90% CI gate failed on it at 85.71%, a pre-existing
  Phase-0 gap that would otherwise have reddened this branch.
- New dependency: `notify` (FS watching); dev-side: `cargo-mutants`.
- CI: new bench job with multiplier gate; hostile-fixture matrix on all
  three OSes; coverage gates unchanged (≥ 90% core crates).
- All consumers are in-workspace; the `helm-api` schema snapshot is
  updated in the same change per the regression contract.

## Decision record

This change is recorded as ADR-0005 (docs/adr/0005-sync-object-safe-vfs-provider.md),
ADR-0006 (docs/adr/0006-osstring-backed-entry-names.md),
ADR-0007 (docs/adr/0007-columnar-listing-table-stable-entry-ids.md), and
ADR-0008 (docs/adr/0008-benchmark-budget-gate-runner-multiplier.md).
