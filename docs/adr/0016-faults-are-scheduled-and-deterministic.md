# 0016. Faults are scheduled and deterministic; crash simulation is abandon-and-inspect

- **Status**: Accepted
- **Date**: 2026-07-27
- **Area**: helm-testkit / fault injection
- **Related**: openspec/changes/archive/2026-07-27-phase-3a-i-write-path-harness/, ADR-0013, ADR-0015

## Context

Phase 1's fault hook was one always-on error per path, consulted only by `list`. `ARCHITECTURE.md`
§8.1 asks for "`EACCES` on the third write, `ENOSPC` at byte 1 GB, latency spikes, torn/partial
writes" — none of which a flag can express. The distinction matters because an operation that fails
*before doing anything* exercises far less than one that fails halfway, and halfway is where
rollback bugs live.

Phase 2A removed five wall-clock-triggered flakes. A crash-safety suite that fires at a different
point on each run is worse than none: it gets re-run until green and then ignored.

## Decision

A fault is a **rule**, not a flag: `effect × target(op kind, scope) × trigger`.

- **effect** — fail with a typed error, short write (accept fewer bytes, *without* an error), inject
  latency, or abandon the handle;
- **scope** — one path, the *n*th distinct path an operation kind touches, or any path;
- **trigger** — after *N* calls, or after *N* bytes.

Two properties are load-bearing. **Deterministic**: rules are evaluated in insertion order, nothing
on the firing path iterates a hash-ordered collection, and injected latency is charged to
`TestClock` — nothing sleeps or reads wall time. **Composable across a sequence**: "the second write
of the fourth file" is directly expressible, because 3A-ii's fault matrix is built on that shape and
retrofitting it would mean rewriting every test written before it.

Scoping is by (path, **operation kind**), so failing `write` on a path leaves `read`, `list` and
`metadata` on it working — which is what makes "fail the copy's write while its read proceeds"
testable at all.

Crash simulation is **abandon-and-inspect**: kill an in-flight write at a chosen byte or call, then
assert what the medium holds. It is explicitly *not* §8.1's checkpoint-level crash-and-restart,
which needs a persisted operation queue to have checkpoints in.

## Alternatives considered

- **Keep the per-path flag and add variants** — rejected: it cannot express *when*, which is the
  only interesting axis for rollback.
- **Wall-clock latency** — rejected: `VfsProvider` is synchronous and the engine owns the threads
  (ADR-0005), so a blocking delay burns real time on every runner.
- **Claim §8.1's full crash-and-restart** — rejected: describing a foundation as a finished building
  is how a project ends up believing it has a guarantee it never built.
- **Chosen — a schedule, deterministic and composable, with crash scope stated honestly.**

## Consequences

### Positive
- The shapes §8.1 names are expressible today, and 3A-ii's matrix has the composition primitive it
  needs.
- `unfired_faults()` makes a schedule that never matched loud. A misspelt path otherwise looks
  exactly like a passing test — so every fault test asserts its rule actually fired.

### Negative
- Determinism is a property of the implementation, not of the type system. It is guarded by a
  property test that runs the same scenario repeatedly and compares firing points; a future change
  reintroducing hash iteration on the firing path is caught only there.
- The harness can now express failures no real medium produces. That is the point, and it means a
  passing fault test proves the *code* handles a shape, not that the shape occurs.

### Neutral
- `Fault::Error` survives as sugar over the schedule, so `list` behaves exactly as it did and there
  is one mechanism rather than two.

## References

- Archive: `openspec/changes/archive/2026-07-27-phase-3a-i-write-path-harness/`
- Specs: `openspec/specs/fault-injection/spec.md`, `openspec/specs/crash-simulation/spec.md`
- Implementation: `crates/helm-testkit/src/fake_vfs/faults.rs`
- Usage: `docs/core-guide.md` § "Fault injection", § "Crash simulation — abandon and inspect"
