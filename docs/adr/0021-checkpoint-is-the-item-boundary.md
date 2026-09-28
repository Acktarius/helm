# 0021. A checkpoint is an item boundary; resume redoes the in-flight item

- **Status**: Accepted
- **Date**: 2026-07-30
- **Area**: helm-ops / queue persistence
- **Related**: openspec/changes/archive/2026-07-30-phase-3a-ii-operation-engine/, openspec/changes/archive/2026-09-28-copy-engine-throughput/, ADR-0012, ADR-0013, ADR-0014
- **Amended**: 2026-09-26 — staging-tag durability may be per batch, and
  checkpoints are keyed by item index so items may complete out of order
  (change `copy-engine-throughput`; see "Batched in-flight records" below)

## Context

`ARCHITECTURE.md` §8.1 asks for kill-and-restart at every checkpoint. Chunk-level
checkpoints look attractive for a multi-gigabyte file, but ADR-0012 makes each item's
publish atomic and ADR-0013 makes a failed chunk poison the handle — there is no partial
file to seek back into.

Orphans left by `SIGKILL` are invisible through the provider surface (ADR-0014). Recovery
needs a durable tag journaled *before* the staging artefact exists.

## Decision

- One user action is **one job** containing one **item** per filesystem entry it affects.
- A **checkpoint is an item boundary**, recorded as an append-only JSON Lines journal entry
  and fsynced. Torn tails are discarded on reopen.
- Resume **redoes the in-flight item from byte zero**. That cost is stated in the spec, not
  discovered by a user.
- The engine chooses a `staging_tag`, journals `(destination, tag)` before opening the
  write handle, and recovery calls `VfsProvider::discard_incomplete`.
- Process shutdown is **Abandoned**, not `Cancelled`: only a user's cancel is terminal, so
  fire-and-forget work remains redeemable after the submitting process exits. There is no
  daemon — a job runs inside the invocation that submitted it.

### Batched in-flight records (amended 2026-09-26, copy-engine-throughput)

Journaling and fsyncing one `Started` record per item made the journal a
serial step in front of every small file. The amendment keeps the checkpoint
where it was and makes only the *pre-write* durability coarser:

- **The checkpoint stays the item boundary.** A `Finished` record per item is
  still the only claim of progress; nothing finer than an item is recorded.
- **Staging-tag durability may be per batch.** A `StartedBatch` record lists
  `(index, destination, tag)` for several items of one job and is made
  durable by **one** fsync, which returns before a write handle exists for
  any item of the batch. The invariant is unchanged — no staging artefact
  exists that the journal does not already name — only its granularity.
  Serially run items keep writing `Started`.
- **Checkpoints are keyed by item index, and completion may be out of
  order.** Items of one batch finish in any order. Replay tracks the finished
  indices; the cursor is the **lowest index not recorded complete**, and the
  indices above it that are recorded complete are carried into the recovered
  job, which skips them. Resume therefore starts at the lowest unfinished
  item and never executes a completed item again, whatever its index.
  Recovery discards every destination still recorded in flight, however many
  one batch record left behind.
- **Format 4 is declared on the first batch.** The journal stays at format 3
  until a job first writes a batch; that write carries the `Version(4)`
  transition, so a journal that never holds a batch stays readable by an
  older build, and one that does is **refused** by it at the transition
  rather than truncated at the first record it cannot parse as if that were a
  torn tail. Older journals — one `Started` at a time, in order — recover
  exactly as before.

## Alternatives considered

- **Chunk-level checkpoints** — rejected: contradicts ADR-0013; records a position nothing
  can seek to.
- **Engine deletes staging files by name prefix** — rejected: next provider stages
  differently (ADR-0012's argument unchanged).
- **Treat process drop as cancel** — rejected: made fire-and-forget submissions
  permanently unfinishable (FINDING-8).
- **Keep one fsynced `Started` per item and only parallelise execution**
  (amendment) — rejected: the per-item fsync is exactly the serial cost a
  batch exists to share.
- **A contiguous-prefix cursor with no out-of-order record** (amendment) —
  rejected: an item that finished ahead of a slower sibling would be redone
  after a kill, rewriting a destination the journal already called complete.

## Consequences

### Positive
- Kill-at-every-checkpoint is falsifiable against a real child `SIGKILL`, not a panic.
- Journal format is `cat`-readable when a user has to send a broken queue.

### Negative
- A kill 3.9 GB into a 4 GB file redoes all 4 GB until a later phase adds resumable
  partial writes.
- (Amendment) A kill redoes at most one batch: every item of the batch that
  had not recorded `Finished` runs again from byte zero. Batches are capped in
  size, so that bound stays small.
- (Amendment) Downgrade is refused once a queue has held a batch: a build that
  predates format 4 will not open that journal.

### Neutral
- Cross-device move is rename-then-fall-back; copy-then-delete never destroys the source
  before the copy publishes.

## References

- Archive: `openspec/changes/archive/2026-07-30-phase-3a-ii-operation-engine/`
- Amendment: `openspec/changes/archive/2026-09-28-copy-engine-throughput/` (design §D5)
- Specs: `openspec/specs/queue-persistence/spec.md`, `openspec/specs/crash-simulation/spec.md`,
  `openspec/specs/operation-engine/spec.md`
