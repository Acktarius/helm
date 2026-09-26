## Context

See proposal.md — Why. Current execution of one plain copy item (traced 2026-09-25):

- `run_job` (helm-ops `engine.rs`) runs one item at a time on one thread per job. Per
  item it appends a `Started` record (write + `sync_data`), executes, then writes an unsynced
  `Finished` after the checkpoint lock.
- `runner.rs` `execute_copy` stats the target (`occupant()`), resolves policy, then tries
  `provider.fast_copy`, falling back to the streaming path (64 KiB chunks).
- `LocalProvider` streaming `publish` does `flush` + `sync_all` then `fs::rename` (which
  replaces) under a process-wide mutation lock; it hashes every chunk with blake3 for undo
  proofs. The Windows fast copy is a stub (`segmented_std_copy` + `sync_all`); Linux
  (FICLONE / `copy_file_range`) and macOS (`clonefile`) do not fsync.
- Journal replay keeps `in_flight` as a LIFO `Vec` popped on each `Finished` regardless of
  index, and the cursor as `last Finished index + 1`.
- Single-in-flight state in `JobRecord`: `cursor`, `current_item`, `samples`, `once`,
  `parked_on`, `finalizing`, positional file-outcome rows.
- Undo effects are appended in checkpoint order and reversed in reverse order; directories
  precede their children because the plan is pre-order.

Measured (5000 × 5 KB, NTFS, release): engine 248–282 files/s; without the data fsync
512 (no journal) / 350 (journal); `std::fs::copy` ~1100 ×1, ~2400–2900 ×8.

## Goals / Non-Goals

**Goals:**
- Small-file copy within 0.8 of native single-threaded copy on Linux and Windows, measured
  by the soak whole-forest ratio; large-file ratio stays ≥ 0.95.
- No new UI stall: submission, progress and pause/cancel stay responsive at any job size.
- Crash-safety invariants unchanged: no orphan, no partial file under a final name, no
  completed item redone, none skipped.

**Non-Goals:**
- Cross-job concurrency (stays one running job at a time).
- Parallel large files (> 16 MiB), SFTP/archive parallelism, batched trash, recursive
  no-undo delete, compact submission requests, timestamp preservation — follow-ups.
- Power-loss durability of freshly published files.

## Decisions

### D1 — Drop the per-file data fsync (all platforms)
The staged rename already guarantees that a process crash never exposes a partial file.
An fsync per file buys power-loss durability only, costs ~2× on NTFS, and native tools
(`cp`, Explorer, robocopy) don't pay it. Linux/macOS fast paths already skip it; the
streaming path and Windows follow. *Alternatives:* keep it (half speed on Windows);
"safe copy" setting (YAGNI — nobody asked, and the default would still be off).
ADR: new "no per-file data fsync; atomic publish is the guarantee".

### D2 — Windows fast copy via `CopyFileExW`
Replace the stub with `CopyFileExW(source, staging, progress_cb, cancel_flag,
COPY_FILE_FAIL_IF_EXISTS)`; the progress routine forwards bytes to the existing segment
callback and returns `PROGRESS_CANCEL` when it answers false (→ `Interrupted`, staging
removed). The Win32 call lives in `helm-platform` (`native_copy.rs`), which already
depends on `windows` 0.61 with `Win32_Storage_FileSystem`; `helm-vfs` gains no new
dependency. `CopyFileExW` preserves mtime/attributes;
accepted platform difference, filed as a finding.

### D3 — No-replace publish reporting AlreadyExists
`WriteOptions` gains `no_replace: bool` (default `false` = today's replacing publish);
fast copy options gain the same. Only the runner opts in (copy items without a scan-known
collision). Defaulting to no-replace was rejected during implementation: archive rewrites,
the CLI, the mount layer, conformance cases and ~30 test files overwrite on purpose, and
none of them is where the silent-overwrite risk lives.
Publish uses Windows `MoveFileExW` without `MOVEFILE_REPLACE_EXISTING`, Linux
`renameat2(RENAME_NOREPLACE)` (fallback `link` + `unlink` where unsupported), macOS
`renamex_np(RENAME_EXCL)`. On occupied: staged artefact removed, the existing
`VfsError::AlreadyExists { path }` returned (it already mirrors the OS error kind); the
runner reads the occupant's metadata only on that rare path to build the `Collision`.
FakeVfs, SFTP (open-exclusive rename / `posix-rename` absent → check +
rename with documented window) and archive writers implement the same outcome; the shared
conformance suite gets the cases.

Runner: items whose plan carries **no** collision skip `occupant()` and copy with
`no_replace: true`. On `AlreadyExists` at publish, the runner resolves the policy then: Fail → failure,
Skip → skipped, Ask → park (re-run on resolution), Overwrite → re-run the item with
`no_replace: false` (the staged copy was discarded — collisions are rare, so a second copy
is cheaper than keeping staged handles alive across a decision). Items with a scan-known
collision keep today's check-first path (backup stash, replacing publish when policy says).
Every other caller keeps the default; the audit confirms none of them relies on a
no-replace outcome it does not request.

*Alternative:* keep the stat (costs one syscall per file and leaves the replace window).

### D4 — Proof hashing only on request
`WriteOptions::require_proof` (default `false`) tells a provider whether a streamed proof
is wanted; the local handle creates its blake3 hasher only then. Every streamed proof the
runner receives is consumed into the item's undo effect, so the runner requests one on
every streaming copy, create-file and pack write (not from `require_copy_proof`, which only
decides whether to forgo fast copy — KF2). Archive rewrites and the mount path do not
request one and stop hashing whole files. No behaviour change where proofs are produced.

### D5 — Journal group commit via `StartedBatch`
New record `StartedBatch { job, items: [{ index, target, tag }] }`, written with one
`append` (fsync) before any handle of the batch exists. Serial items keep `Started`.
`Finished` unchanged (per item, unsynced, any order).

Replay: `in_flight: BTreeMap<usize, (target, tag)>` (insert on Started/StartedBatch, remove
on Finished of that index), `finished: BTreeSet<usize>` for indices ≥ cursor, `cursor` =
lowest index not finished (advanced as the contiguous prefix completes). Recovered jobs
carry the `finished` set; the run loop skips those indices. Old journals (only `Started`,
in order) produce identical state — covered by a golden-journal test. ADR-0021 amended:
checkpoint stays the item boundary; staging-tag durability is per batch.

### D6 — Batch executor inside the job (approach 1)
`run_job` alternates two modes:

- **Serial step** (today's code path) for barrier items.
- **Batch step**: take the maximal run of consecutive eligible items starting at the cursor,
  capped at 64 and at the provider's width budget; write `StartedBatch`; run them on
  `W = min(provider.parallel_items(src, dst), batch_len)` scoped threads pulling from a
  shared index queue; each completion checkpoints under the jobs lock exactly as a serial
  item does (counters, file-outcome row, undo facts tagged with item index, `Finished`).
  The step ends when every dispatched item has settled.

Eligibility: `CopyFile` with known size ≤ 16 MiB, no scan-known collision, and whose parent
directory is not created by an item inside this batch (a parent `EnsureDir` earlier in the
plan is necessarily a barrier that already completed); file `Delete` (its directory's
remove item is a barrier later in the post-order plan). Everything else is a barrier. A plan-free copy that meets an occupant only at publication under
Overwrite stays in its batch: its backup is tag-scoped to its item (`j{id}-i{index}`) and
committed under the provider's mutation lock, so it cannot interfere with siblings.

Stop rules: workers check `Control` before taking the next index; a park, a Stop-policy
failure, pause or cancel sets a `halt` flag so no further index is dispatched; in-flight
items settle normally (running copies observe `Interrupted` via Control within one chunk).
A parked item leaves the batch, the batch drains, the job parks; on resolution the item
re-runs serially.

Observation: `current_item` = most recently started in-flight item; per-item timing
samples reset on each start (bounded ring unchanged); positional file-outcome rows become
index-addressed. Undo facts carry the item index and are sorted by index when the receipt
is armed, so reverse execution stays leaf-first.

`VfsProvider::parallel_items(&self) -> usize` (default 1); `LocalProvider` returns 8;
`MountedProvider` resolves both mounts and returns the minimum; FakeVfs configurable
(default 1) so existing deterministic tests are unchanged and parallel tests opt in.

*Alternatives:* continuous sliding window with a journal-writer thread (better for mixed
sizes; more moving parts); provider `copy_many` (loses per-item semantics). Batch-end
waits are bounded by the 16 MiB cap.

### D7 — Per-job source event throttle
`Shared::touch` callers route through `emit_throttled(job)`: an event is emitted if ≥ 50 ms
of the engine clock passed since the job's last emission; otherwise the job is marked dirty
and the next emission (or the job's settle/state change, which always emits) carries it.
A per-job deadline check at each checkpoint flushes a dirty job so the last state is never
lost. Uses `shared.clock` so the stepped test clock keeps emission reproducible.

### D8 — Gate and CI
`copy-tree` computes `copy-tree-whole-forest-throughput-ratio` (already measured) against
`AtLeast 0.8`; `soak.yml` gains a `windows-latest` matrix leg running the smoke profile.
The requirement is replaced (REMOVED + ADDED) because OpenSpec forbids dropping the
"recorded but not gated" scenario through MODIFIED.

## Risks / Trade-offs

- [Power loss right after publish can leave an empty/truncated file under its final name]
  → Same as native copy tools; stated in the vfs-write requirement and the ADR.
- [No-replace rename unavailable (old kernels, some network filesystems)] → Linux falls
  back to `link`+`unlink` (atomic no-replace on POSIX); SFTP documents its check+rename
  window; conformance suite pins each provider's behaviour.
- [Parallel writes contend on the process-wide publish lock] → Lock covers only the rename
  (microseconds); measured in group C; lock scope narrowed if it shows up.
- [Out-of-order completion breaks an assumption hidden in observation/undo code] →
  W = 1 reproduces today's behaviour exactly (all existing tests), parallel tests assert
  equality with W = 1 results; crash tests visit mid-batch kill points.
- [Journal written by this version is unreadable by older builds] → Downgrade unsupported,
  as with earlier record additions; noted in release notes.
- [CopyFileExW semantics (attributes, ADS, sparse, encrypted files) differ from std copy]
  → Conformance on Windows runner; ADS/EFS behaviour documented; fallback signal on
  failure keeps the generic path available.
- [Windows soak runner speed/variance] → Smoke profile only; ratio vs robocopy on the same
  runner cancels most variance; multiplier discipline unchanged.

## Migration Plan

Additive record kind; no data migration. Rollback = revert the change (journals written
by the new version must be drained or discarded before downgrading — documented).

## Open Questions

- Exact `W` for `LocalProvider` (8 chosen from the ×8 measurement); tune after group C
  numbers without changing specs (spec only requires > 1).
