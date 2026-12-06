## Why

Copy and move in Helm are all-or-nothing, unverified and run at full speed. Total Commander's F5/F6 dialog offers "Only files of this type" (with `|` excludes and folder excludes), a "Verify" checkbox and a background-transfer speed limit; Directory Opus has copy filters and verify; ForkLift has transfer limits. Users copying a source tree without `node_modules/`, offloading camera cards that must be re-read, or copying to a NAS without saturating the link currently need another tool. The `transfer-request` and `operation-engine` specs have no filter, verify or rate-limit concept. The December 2026 review lists this gap in `docs/roadmap.md` §8, and R27 (verified offload) builds on it.

## What Changes

- **Transfer filter (copy and move):** an optional filter of include file patterns, exclude file patterns and exclude folder patterns. Patterns are basename wildcards (`*`, `?`) using the same vocabulary as Find's `exclude_files` / `exclude_folders` and the same matcher. The dialog and CLI also accept TC-style text (`*.txt *.doc | *.bak node_modules\`). The scan applies the filter: excluded folders are pruned before listing, and folders left with nothing to copy are not created. The job reports explicit counts of files and folders the filter left out. A filtered move moves only matching files and never removes a source folder that still holds entries.
- **Verify (copy and move):** an optional per-job verification. The generic copy loop hashes source bytes as it reads them (SHA-256, the shared streaming hasher from `split_combine.rs` and `duplicates-and-checksums`). Before the destination is published, the provider reads back the staged artefact, and the engine compares the two digests. A mismatch discards the staged artefact, so a bad copy is never published. An overwritten occupant is not touched, nothing goes into the undo receipt, and retry is safe. Verified items never take the provider fast path: a reflinked copy shares its source's extents, so re-reading it proves nothing about the write. Failures are recorded per file in the queue, Details and history.
- **Speed limit:** a per-job limit and a global limit for all running transfers. Both are token buckets driven by the engine's injectable monotonic clock. Either can change while a job runs and takes effect within one chunk. Waiting on the bucket honours pause and cancel within the existing bounded delay. The global limit is a setting; the per-job limit is a job command and is journaled.
- **Recovery, conflicts, undo:** the options are part of the accepted, journaled request (format transition, so older readers refuse instead of running unfiltered or unverified work). Excluded entries never produce collisions. Verification completes before any overwrite backup is taken. Undo receipts are unchanged in shape.
- **Every surface:** desktop and TUI transfer dialog Options (filter field with live interpretation, Verify checkbox, speed limit), a speed-limit control in job Details, verify and filter counts in Details and history, the `helm-cli copy/move --filter/--include/--exclude-files/--exclude-folders/--verify/--speed-limit` flags, `helm-cli jobs speed-limit`, and `--json` summaries.

## Capabilities

### New Capabilities

- `transfer-filter`: Include/exclude pattern filter for copy and move, applied during the scan with folder pruning and truthful skip counts.
- `transfer-verify`: Optional pre-publish verification of copied files by streaming hash comparison, with per-file failure reporting.
- `transfer-rate-limit`: Per-job and global token-bucket speed limits, adjustable while running, with deterministic stepped-clock behaviour.

### Modified Capabilities

- `transfer-request`: the dialog offers filter, verify and speed-limit options and states them, with unknown totals when filtered.
- `operation-engine`: the fast-path negotiation excludes verified items and items started under a speed limit.
- `queue-ui`: Details and history show filter counts, verify outcomes and the effective limit; a running job's limit is adjustable.
- `queue-persistence`: transfer options and per-job limit changes are journaled through a format transition.
- `vfs-provider`: optional staged read-back before publication.
- `fake-vfs-harness`: FakeVfs implements staged read-back and can corrupt a staged artefact.
- `settings-store`: `transfer.verify` and `transfer.speed_limit` settings.
- `frontend-api`: additive transfer options, speed-limit command, observation fields and failure kinds (snapshot update).

## Impact

- `crates/helm-vfs`: `Capabilities::staged_readback`, `WriteHandle::finish_after_check`, implemented for `LocalProvider` and the SFTP provider. Archive writers and other providers do not advertise it. The shared basename matcher (see `helm-ops` below) is added.
- `crates/helm-ops`: `TransferOptions { filter, verify, speed_limit }` on Copy/Move/CopyTo/MoveTo. Filter applied in `plan.rs` scan, verify in `runner.rs`, the `RateLimiter` (token bucket) with the engine `Clock`, and journal format transition. The shared basename wildcard matcher (`glob_match` / `BasenameExclusions`) moves from `helm-core::name_filter` into `helm-vfs::name`. Both `helm-core` and `helm-ops` already depend on `helm-vfs`, so Find and transfers share one algorithm. The streaming hasher is extracted from `split_combine.rs`, or reused if checksum-tools has extracted it already.
- `crates/helm-core`: filter text parser and validation, settings fields, settings → engine global limit wiring, command registry.
- `crates/helm-api`: additive wire types; snapshots.
- `crates/helm-testkit`: FakeVfs staged read-back and corruption fault.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: dialog options, Details/history, CLI flags.
- Dependencies: none new (`sha2` is already a direct `helm-ops` dependency). An ADR records the verify-before-publish and throttle design.
- Docs: `docs/user-guide.md`, `docs/tc-migration.md`, `docs/running-helm.md`, `docs/agent-settings-guide.md`, `docs/settings-ux.md` quick check, `docs/roadmap.md` §8, `docs/tech-stack.md` (pattern-matching and checksum rows note the shared reuse), `crates/helm-core/settings.toml.example`. No environment variables are added.

## Decision record

This change is recorded as ADR-0176 (docs/adr/0176-verify-transfers-before-publishing.md).
