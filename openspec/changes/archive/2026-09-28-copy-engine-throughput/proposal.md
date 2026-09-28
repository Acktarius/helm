## Why

Copying many small files runs at a fifth of native speed: 135k files (692 MB) took about
nine minutes on local NTFS, where `robocopy` takes under two. Measured on 5000 × 5 KB files
(release build), the engine does ~250 files/s against ~1100 for a single-threaded
`std::fs::copy` and ~2400 for eight threads. The cost is per item, not per byte:

- every published file is fsynced before its rename (Windows and the streaming path; the
  Linux fast path already skips it, like `cp`) — removing it alone doubles throughput;
- every item makes its staging tag durable with its own journal fsync (~30 % once the data
  fsync is gone);
- the Windows "fast copy" is a stub (segmented std copy) instead of the `CopyFileExW` the
  `local-provider` spec already requires;
- one job runs one item at a time, although small independent files can run in parallel.

The small-file ratio is not gated today, so none of this was caught.

## What Changes

- **No per-file data fsync before publish** on any platform. The atomic staged rename stays
  the guarantee: a process crash never exposes a partial file. Power-loss durability of a
  freshly published file matches native `cp` / Explorer (power loss is already outside the
  crash-simulation scope).
- **Windows fast copy uses `CopyFileExW`** into the staged artefact, with its progress
  callback driving cancel and progress.
- **No-replace publish on request**: a caller can ask a provider to publish a staged write
  without replacing an existing entry and get a typed already-exists outcome; the runner asks
  for it on every copy whose plan found no collision. The runner drops its pre-copy occupant check for items
  without a scan-known collision and applies the conflict policy when publish reports one —
  closing today's check-then-rename window in which a file created meanwhile was silently
  replaced.
- **Undo proof hashing only when a proof is requested.**
- **Journal group commit**: a batch of items makes all its staging tags durable with one
  `StartedBatch` record and one fsync. Replay tracks in-flight and finished items by index;
  resume starts at the lowest unfinished index and skips finished items beyond it.
- **Parallel small items within one job**: consecutive independent file copies (≤ 16 MiB,
  parent present) and file deletes run on up to *W* workers, *W* advertised by the provider
  (local 8, every other provider 1 — unchanged behaviour). Directories, renames/moves, pack,
  backed-up overwrites and scan-known collisions stay serial barriers.
- **Job events are throttled at the source** to at most one per job per 50 ms; state
  transitions and terminal outcomes are emitted immediately.
- **Small-file throughput becomes a gated soak metric** (whole-forest ratio ≥ 0.8 of the
  native single-threaded copy), run nightly on Linux and Windows.

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `vfs-write`: publish obligation clarified (complete and flushed from process buffers; no
  power-loss sync required); caller-requested no-replace publish reporting already-exists;
  providers advertise how many items may run in parallel.
- `queue-persistence`: staging tags may be made durable per batch; replay is keyed by item
  index so several items may be in flight and finish out of order.
- `operation-engine`: parallel execution of small independent items within a job, barriers,
  stop rules and undo ordering; progress determinism restated for parallel width and
  source-throttled events; runner resolves publish-time collisions.
- `crash-simulation`: kill points inside a batch of in-flight items.
- `local-provider`: no fsync before publish; no-replace rename per platform; parallel hint.
- `soak-scenarios`: whole-forest (small-file) ratio gated at ≥ 0.8.
- `soak-release-gate`: nightly smoke soak runs on Windows as well as Linux.

## Impact

- **Code**: `crates/helm-ops` (engine run loop, batch executor, journal records and replay,
  runner publish-collision path, event throttle), `crates/helm-vfs` (provider trait: no-replace
  publish + parallel hint; `local_write.rs`, `local_fast_copy.rs` Windows `CopyFileExW`;
  mounted provider delegation; FakeVfs and SFTP conformance), `apps/helm-cli` soak copy-tree
  gate, `.github/workflows/soak.yml`.
- **Dependencies**: `windows` crate (already in the workspace via `helm-platform`) added to
  `helm-vfs` for Windows only.
- **Persistence contract**: new journal record kind; older journals still replay. A journal
  written by this version is not readable by older builds (downgrade is not supported, as
  for earlier record additions).
- **Docs/ADRs**: ADR-0021 amended; new ADR for "no per-file data fsync"; `docs/soak.md`
  budgets.
- **Follow-ups (separate changes)**: batched trash, recursive no-undo delete, compact
  request form for instant submission, cross-platform timestamp preservation.

## Decision record

This change is recorded as ADR-0116 (docs/adr/0116-atomic-publish-without-per-file-data-sync.md)
and amends ADR-0021 (docs/adr/0021-checkpoint-is-the-item-boundary.md, "Batched in-flight records").
