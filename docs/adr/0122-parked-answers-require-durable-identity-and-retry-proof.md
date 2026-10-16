# 0122. Parked answers require durable identity and positive retry proof

- **Status**: Accepted
- **Date**: 2026-10-16
- **Area**: Operations, recovery and shared API
- **Related**: [ADR-0022](0022-conflict-parks-as-data.md), [ADR-0123](0123-core-owns-confirmed-transfer-intents.md), [copy-move-dialog archive](../../openspec/changes/archive/2026-10-16-copy-move-dialog/)

## Context

A collision already survives its frontend as a parked engine question. Supplied
names and item failures need the same ownership across desktop, CLI, TUI and
recovery. A failed operation may have published a destination or completed the
copy part of a Move. Repeating it requires evidence about that exact attempt.

## Decision

Keep questions and accepted answers in the operation engine and recovery
journal. Sync each question and accepted answer before publishing its state
change. Use separate serializable named-collision and failure-answer commands.
Revalidate an optional displayed generation under the mutation lock; generation
is an observation within one engine lifetime, with no restart CAS guarantee.

A supplied raw basename answers one collision. Its type carries neither
apply-to-all nor a submit-time policy. Durably bind the effective destination
before execution, validate provider filename geometry and require strict
write-time no-replace publication. An occupied alternative parks again. A later
explicit Overwrite remains a separate observed answer.

Offer Retry only for a supported operation and exact plan range with positive
per-attempt evidence of no effect or completed staging/backup restoration.
Unknown effects, initial Scan failures and source removal after a landed Move
do not qualify. Persist exact failure identity, paths, proof and effect facts;
replay must revalidate permission. An accepted Retry recovered as queued work
still requires explicit ResumeRecovered. Skip, SkipAll and Abort preserve
completed effects and truthful counts; SkipAll affects this job's remainder.

Capture bounded collision metadata when the worker parks, outside queue locks,
and retain it with the question. Queries derive available decisions from stored
state without provider work. Frontends present those choices and explicit
unavailable facts or reasons; dismissal changes presentation only.

## Alternatives considered

- **Frontend callbacks** lose unresolved questions when their owner exits.
- **Retry every Failed item** can repeat a completed effect or destroy data.
- **A named policy or apply-to-all name** cannot describe later collisions.
- **Re-execute after recovery to discover a question** risks another effect.

## Consequences

### Positive

All frontends share a headless, durable answer path. Exact identity and positive
proof bound mutation authority, and supplied names retain write-time safety.

### Negative

The journal retains more decision state. Providers with ambiguous effects
conservatively expose unavailable Retry even when a manual repair is possible.

### Neutral

Continue/Stop and derived Rename retain their existing meanings. This decision
does not repair unrelated legacy publication or after-effect recovery gaps.

## References

- [Archived design and retry decisions](../../openspec/changes/archive/2026-10-16-copy-move-dialog/design.md)
- [Conflict policy](../../openspec/specs/conflict-policy/spec.md)
- [Shared frontend API](../../openspec/specs/frontend-api/spec.md)
- [Queue presentation](../../openspec/specs/queue-ui/spec.md)
