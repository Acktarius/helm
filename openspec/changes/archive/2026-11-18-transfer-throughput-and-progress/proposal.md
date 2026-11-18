## Why

After phases 1 and 2, a fresh 135,311-file CLI copy takes 205.6 seconds and reports no rate in 814 observations; applying Skip to all existing files takes another 109.0 seconds while byte progress stays at zero. Phase 3 addresses the remaining copy cost and makes progress describe the whole job honestly.

## What Changes

- Derive measured byte/file rates and approximate ETA across file boundaries, with bounded monotonic samples and existing pause/recovery fences.
- Account for skipped byte work separately from transferred bytes so overall processing can advance without claiming that skipped data was copied.
- Batch non-mutating skip checkpoints and reuse bounded execution workers where measured work counters expose avoidable cost, preserving write-ahead durability, collision checks, cancellation, ordered receipts and recovery.
- Show useful file-count progress for small files, shared-parent source summaries, and neutral copied/skipped/failed history with normal bounded initial paging.
- Add a small-file case to the CLI benchmark gate, record its budget, and verify the same native workload against a contemporaneous single-threaded robocopy reference.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `operation-engine`: job-wide timing, skipped-work accounting, efficient bounded execution and common-parent route facts.
- `queue-persistence`: durable batching of non-mutating skip checkpoints and recoverable skipped-work facts.
- `queue-ui`: small-file progress/rates, explicit skipped outcomes and useful initial history paging.
- `ci-reliability`: a named small-file benchmark case and documented throughput budget.
- `vfs-provider`: read-only routing scopes for measurement intervals, independent of mutation proofs.
- `frontend-api`: additive skipped-work and file-rate facts with legacy unknowns preserved.

## Impact

helm-ops, helm-api's additive observation/progress data and deliberate schema snapshot update, core adapters, CLI product/benchmark paths, desktop and TUI queue presentation, tests and scoped docs. No new dependency is planned. Existing journal shapes remain readable; no accepted intent or mutation may be acknowledged ahead of its durability boundary. Phases 4-6, conflict-layout redesign, undo policy changes and general listing work remain out of scope.

## Decision record

This change is recorded as [ADR-0142](../../../../docs/adr/0142-measure-transfer-jobs-and-separate-skipped-work.md): job-wide transfer measurements, separate skipped work and durable non-mutating skip batches.
