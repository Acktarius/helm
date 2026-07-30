# 0022. A conflict parks the job as data; the resolution arrives as a command

- **Status**: Accepted
- **Date**: 2026-07-30
- **Area**: helm-ops / frontend-api
- **Related**: openspec/changes/archive/2026-07-30-phase-3a-ii-operation-engine/, ADR-0002, ADR-0004

## Context

A collision the pre-scan did not predict still needs a human decision. The obvious design —
a prompt closure the engine calls — is unavailable under ADR-0004: the core may sit across a
socket, and an event is not a question.

A job must also never silently overwrite. Defaults matter: a non-interactive CLI that parks
forever or skips quietly both lose the user's expectation.

## Decision

- Every job carries an explicit `ConflictPolicy::{ Ask, Overwrite, Skip, Rename, Fail }`.
  There is no silent path.
- A GUI submits `Ask`. `helm-cli` defaults to **`Fail`** and takes a flag for the others.
- Under `Ask`, an unpredicted collision transitions the job to `AwaitingDecision`, journals
  the conflict, and emits `JobUpdated`. The frontend re-queries and sends
  `Command::ResolveConflict { job, decision, apply_to_all }`.
- Parked state survives process restart because it is journaled, not held in a dead closure.
- Item failures under `ErrorPolicy::Continue` (the default) leave the job
  `CompletedWithErrors`, distinct from `Completed`. Failures are queryable through a
  bounded window (ADR-0002).

## Alternatives considered

- **Prompt callback from the engine** — rejected: ADR-0004; also blocks a UI thread inside
  a prompt with no recoverable state.
- **CLI defaults to `Skip` or `Ask`** — rejected: skip silently does less than told; ask
  parks forever without a human.
- **One terminal "done" state** — rejected: callers would report success on a copy that
  skipped or failed items.

## Consequences

### Positive
- Conflict protocol is plain data both ways — scriptable, reconnectable, snapshot-guarded.
- Apply-to-all and one-shot decisions compose without a second channel.

### Negative
- Wordier and slower than an in-process prompt; every parked job needs UI (Phase 3B) or a
  CLI resolve step.

### Neutral
- Pre-scan collisions are an optimisation; write-time checks remain authoritative (no TOCTOU
  trust in the scan).

## References

- Archive: `openspec/changes/archive/2026-07-30-phase-3a-ii-operation-engine/`
- Specs: `openspec/specs/conflict-policy/spec.md`, `openspec/specs/frontend-api/spec.md`,
  `openspec/specs/operation-engine/spec.md`
