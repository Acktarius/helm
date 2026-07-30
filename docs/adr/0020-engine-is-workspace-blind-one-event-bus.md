# 0020. The operation engine never sees the workspace; one event bus carries both streams

- **Status**: Accepted
- **Date**: 2026-07-30
- **Area**: helm-ops / helm-core / frontend-api
- **Related**: openspec/changes/archive/2026-07-30-phase-3a-ii-operation-engine/, ADR-0004, ADR-0010

## Context

The operation engine must report job progress to frontends that may sit across a socket
(ADR-0004). Listing traffic already flows through the workspace event bus. Giving the engine
its own stream would force every transport to merge and re-sequence two independent sources
to keep events resumable.

Separately, the engine must not depend on panes, tabs, or selection — those are workspace
concerns, and `helm-ops` must stay usable from `helm-cli` without a dual-pane session.

## Decision

`helm-ops` depends on `helm-vfs` and `helm-api` only. The engine is constructed with an
**in-process event sink** (`Fn(JobEvent) + Send + Sync`) and knows nothing about the
workspace. `helm-core` supplies a sink that republishes into the existing bus, so the wire
carries **one** ordered stream.

`Workspace::events()` (borrowed, non-`Sync` receiver) is replaced by
`Workspace::subscribe()`, which returns an owned, movable subscription — so a consumer can
hold the workspace shared *and* pump events (FINDING-2).

An in-process callback from engine to core is allowed: ADR-0004's prohibition is on
`helm-api`, not on a compile-time link inside one process.

## Alternatives considered

- **Engine exposes its own stream** — rejected: every transport becomes a merge point, and
  resume loses a single watermark.
- **Engine depends on `Workspace`** — rejected: cycles the crate graph and couples jobs to
  dual-pane state `helm-cli` does not need.
- **Keep the borrowed `events()` API and poll** — rejected: Phase 2B already paid a 16 ms
  loop for it; job traffic is an order of magnitude heavier.

## Consequences

### Positive
- One resume point for listing and job events; ADR-0004's serve loop has one pump.
- `helm-ops` stays testable against `FakeVfs` with no workspace fixture.

### Negative
- Constructing an engine without a sink that reaches the bus silently drops job events;
  a dedicated subscription test is required (and now exists).

### Neutral
- Desktop stays write-free until the queue UI (Phase 3B); `helm-cli` is this phase's driver.

## References

- Archive: `openspec/changes/archive/2026-07-30-phase-3a-ii-operation-engine/`
- Specs: `openspec/specs/operation-engine/spec.md`, `openspec/specs/workspace-session/spec.md`,
  `openspec/specs/frontend-api/spec.md`
