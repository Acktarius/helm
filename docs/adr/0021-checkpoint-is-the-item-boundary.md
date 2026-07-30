# 0021. A checkpoint is an item boundary; resume redoes the in-flight item

- **Status**: Accepted
- **Date**: 2026-07-30
- **Area**: helm-ops / queue persistence
- **Related**: openspec/changes/archive/2026-07-30-phase-3a-ii-operation-engine/, ADR-0012, ADR-0013, ADR-0014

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

## Alternatives considered

- **Chunk-level checkpoints** — rejected: contradicts ADR-0013; records a position nothing
  can seek to.
- **Engine deletes staging files by name prefix** — rejected: next provider stages
  differently (ADR-0012's argument unchanged).
- **Treat process drop as cancel** — rejected: made fire-and-forget submissions
  permanently unfinishable (FINDING-8).

## Consequences

### Positive
- Kill-at-every-checkpoint is falsifiable against a real child `SIGKILL`, not a panic.
- Journal format is `cat`-readable when a user has to send a broken queue.

### Negative
- A kill 3.9 GB into a 4 GB file redoes all 4 GB until a later phase adds resumable
  partial writes.

### Neutral
- Cross-device move is rename-then-fall-back; copy-then-delete never destroys the source
  before the copy publishes.

## References

- Archive: `openspec/changes/archive/2026-07-30-phase-3a-ii-operation-engine/`
- Specs: `openspec/specs/queue-persistence/spec.md`, `openspec/specs/crash-simulation/spec.md`,
  `openspec/specs/operation-engine/spec.md`
