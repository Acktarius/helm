# 0001. Prove Phase 0 with a tracer-bullet vertical slice

- **Status**: Accepted
- **Date**: 2026-07-23
- **Area**: bedrock / monorepo
- **Related**: openspec/changes/archive/2026-07-23-phase-0-bedrock/, ADR-0002, ADR-0003

## Context

Phase 0 must make P1/P2/P4 honest before feature work, but dumping the entire Bedrock scope (benches, 100k fixtures, full fault matrix) into one change is unreviewable, while pure scaffolding without an end-to-end proof leaves the spine unverified.

## Decision

Deliver Phase 0 as a **tracer-bullet** first: scaffold the full §5.1 workspace (hot path real, others shells), then prove `helm-cli ls` through permanent `api → core → vfs` wiring against `FakeVfs`. Defer Criterion budgets, 100k generators, and the full fault matrix to named follow-on changes.

## Alternatives considered

- **All-of-Phase-0 in one change** — rejected: unreviewable, slow feedback
- **Fully decomposed scaffolding without e2e** — rejected: spine honesty delayed
- **Chosen — tracer bullet** — fastest honest proof of the product loop

## Consequences

### Positive
- Reviewable first commit; `forge e2e run` gates real wiring
- Follow-ons can deepen harness without re-litigating layout

### Negative
- Phase 0 exit spans multiple changes, not one PR

### Neutral
- Empty desktop/tui/ops/platform shells exist early for `cargo build --workspace`

## References

- Archive: `openspec/changes/archive/2026-07-23-phase-0-bedrock/`
- Specs: `openspec/specs/cargo-workspace/`, `openspec/specs/helm-cli-ls/`, `openspec/specs/ci-reliability/`
