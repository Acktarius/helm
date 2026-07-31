# 0024. Recovered jobs show-and-wait; ResumeRecovered arms them

- **Status**: Accepted
- **Date**: 2026-07-30
- **Area**: helm-ops / frontend-api / helm-desktop
- **Related**: openspec/changes/archive/2026-07-30-phase-3b-queue-ui/, ADR-0021, ADR-0022, FINDING-7, openspec/specs/queue-persistence/spec.md

## Context

Reopening a journal reconstructs unfinished work. Auto-resuming on every Helm start would restart writes before the user can inspect destinations. CLI historically reached recovery via a direct engine call desktop could not share (FINDING-7). Ordinary `ResumeJob` means “paused live worker”, not “abandoned after restart”.

Arming every recovered `Queued` job for `start_next` also raced multi-job `--resume`: the first worker that parked freed a slot and auto-started a sibling still awaiting an explicit resume.

## Decision

- Opening a journal **reconstructs** abandoned and parked jobs and does **not** start workers. Desktop default is show-and-wait.
- Recovered non-terminal jobs carry `awaiting_resume` until armed. `startable` requires `!awaiting_resume`, so `start_next` cannot steal unrecovered siblings.
- `Command::ResumeRecovered { job }` is a first-class, snapshot-guarded wire command (registry id `queue.resume_recovered`). It clears `awaiting_resume` for that id and starts **that** job when a slot is free.
- Bulk `Engine::resume_recovered` arms every recovered job then `start_ready` — CLI/tests may use it; desktop and `queue recover --resume` use the per-id command.
- `JobInfo.awaiting_resume` is on the wire so the job panel offers ResumeRecovered only for journal recoveries, not ordinary concurrency waiters.
- Parked conflicts remain parked (ADR-0022); they are not auto-resolved on reopen.

## Alternatives considered

- **Auto-resume on startup** — rejected: opening the app would immediately restart filesystem writes.
- **Discard abandoned jobs on open** — rejected: loses durable intent and completed checkpoints.
- **Overload `ResumeJob`** — rejected: paused live work and recovered abandoned work have different preconditions.
- **Bridge-only resume escape hatch** — rejected: in-process-only; violates transport-neutral API (ADR-0004 / FINDING-7).
- **Leave all recovered jobs startable** — rejected: first ResumeRecovered + park races sibling starts under concurrency 1.

## Consequences

### Positive
- Desktop and CLI share one resume path over the wire.
- Show-and-wait is enforceable in the engine, not only by UI discipline.
- Panel controls stay honest once concurrency > 1 appears later.

### Negative
- Callers must learn two resume commands (`ResumeJob` vs `ResumeRecovered`).
- Recovered parks still need a re-hit after resume before `parked_on` is populated again (pre-existing journal shape).

### Neutral
- Hybrid conflict card and Ask policy remain presentation on top of ADR-0022.

## References

- `openspec/specs/queue-ui/spec.md`, `openspec/specs/queue-persistence/spec.md`, `openspec/specs/frontend-api/spec.md`
- `crates/helm-ops/src/engine.rs` (`awaiting_resume`, `resume_recovered_job`)
- `crates/helm-api` `Command::ResumeRecovered` / `JobInfo.awaiting_resume`
