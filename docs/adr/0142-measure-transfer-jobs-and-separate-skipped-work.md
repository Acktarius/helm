# 0142. Measure transfer jobs and separate skipped work

- **Status**: Accepted
- **Date**: 2026-11-18
- **Area**: Operations / persistence / frontend API
- **Related**: ADR-0105; ADR-0141; `openspec/changes/archive/2026-11-18-transfer-throughput-and-progress/`

## Context

The audit's 135,311-file transfer never produced a rate because each file
finished before its measurement interval qualified. Skipping existing files
also paid mutation-style journal costs while showing zero overall progress.
The UI could not fix either problem without inventing facts. Optimizing these
paths must preserve accepted-intent durability, write-time conflict checks,
publication recovery and ordered Undo.

## Decision

Measure actual streamed bytes and settled streamed files across ordinary file
boundaries at job scope. Keep a bounded, time-spaced monotonic sample ring;
reset its interval after pause/conflict recovery or a changed serving route.
Expire stale rates on inspection. Keep elapsed execution time independent of
the sampling interval and unavailable before this process's execution start.
Frontends consume these engine-owned facts rather than calculating throughput
from listing changes or planned sizes.

Represent skipped byte work separately from transferred bytes. Add them only
when presenting resolved overall work, never when measuring transfer rate.
Recover skipped work from retained plan/outcome evidence; retain unknown for
legacy retired records without that evidence. Small-file views use actual
processed-file counts when no useful partial-byte sample exists. Skipped-only
terminal outcomes remain explicit and neutral.

Keep measurement route fingerprints process-local, pure and independent of
mutation authority. Routers include their revision and nested serving scope
without storage I/O. These values never authorize a write, recovery or Undo;
proved effects still require the existing provider identity and proof checks.
Irreversible outcomes need no repeated identity binding because they authorize
no inverse effect.

Allow bounded, freshly confirmed non-mutating skips to share a durable write.
Persist the existing individual Finished records before publishing their
settled progress. Missing or uncertain collisions return to ordinary execution;
pause/cancel stop further dispatch. A torn tail may repeat a harmless collision
check. Retain every existing starting-before-mutation and publication fence.
Buffer plan encoding before its existing commit/sync, reuse workers behind
the existing bounded batch barriers, and drain dispatched workers before
leaving those barriers.

## Alternatives considered

- **Per-file rate intervals** — rejected because small files never qualify and
  an in-flight sibling can erase another stream's useful interval.
- **Add skipped estimates to transferred bytes** — rejected because it invents
  throughput and makes clients unable to distinguish copying from processing.
- **One unbounded bulk checkpoint or delayed mutation fences** — rejected
  because stop latency and crash recovery would depend on the entire job.
- **A replacement journal format with compressed path/reason payloads** —
  deferred; it requires a separate compatibility decision. Existing record
  groups already remove avoidable syscall and sync work.
- **Chosen** — bounded job measurements, optional resolved-work facts and
  durable groups restricted to independently confirmed non-mutating skips.

## Consequences

### Positive

- CLI, desktop and TUI expose the same measured rates and truthful outcomes.
- Small-file progress remains useful without fabricating partial byte samples.
- Skip batching and worker reuse remove repeated work without weakening
  mutation or Undo authority.

### Negative

- Nullable legacy facts require an item-count fallback in presentation.
- Volatile rates cannot be recovered across process restarts.
- The minimum-time performance gate does not establish median acceleration;
  the archive retains all samples and the remaining copy-tuning target.

### Neutral

- Journal versions 1–7 and existing record tags remain readable.
- API v2 receives additive optional facts; no runtime dependency is added.
- General journal payload compression remains a separate follow-up.

## References

- [Archived change](../../openspec/changes/archive/2026-11-18-transfer-throughput-and-progress/)
- [Native measurements and limits](../reports/ux-audit-2026-11-18-phase3/README.md)
- [Operation contracts](../../openspec/specs/operation-engine/spec.md)
- [Persistence contracts](../../openspec/specs/queue-persistence/spec.md)
- [Routing scope contracts](../../openspec/specs/vfs-provider/spec.md)
