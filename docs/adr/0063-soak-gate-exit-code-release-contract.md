# 0063. The release gate is a soak suite's exit code

- **Status**: Accepted
- **Date**: 2026-08-08
- **Area**: release engineering / helm-cli
- **Related**: openspec/changes/archive/2026-08-08-phase-7-soak-release-gate/, ADR-0008

## Context

MVP-PLAN's Soak bullet ("nightly suite promoted to release gate") had no
implementation and nothing to promote: CI is dispatch-only, there is no release
workflow, and the soak-scale proofs (1M-file copy, watch storms, leak detection,
hours-long transfers) existed only as architecture text. A gate that waits for CI
to exist would not gate anything today.

## Decision

The release gate is `helm-cli soak all --profile full --check`'s exit code,
runnable on any machine now and consumable by any future workflow unchanged. Four
scenarios (copy-tree, watch-storm, nav-leak, remote-transfer) share one harness
contract: PASS/FAIL/SKIPPED with distinct exit codes (SKIPPED only for unmet
preconditions, never assertions); `--profile smoke|full` selects scale on one code
path (smoke is the CI face, full the release ritual); budgets scale by
`HELM_SOAK_MULTIPLIER` under ADR-0008's discipline (strict numbers calibrated on
reference hardware, recorded in `docs/soak.md`); every run appends a JSONL record
with metrics, budgets, multiplier, and build provenance. `soak.yml` ships
dispatchable with its cron committed-disabled until repo CI re-enables; the
release rule lives in `docs/soak.md` as prose a workflow can later enforce
mechanically.

## Alternatives considered

- **Extend `bench --check`** — rejected: a min-of-3 microbench pattern cannot
  express duration runs, growth curves, or event storms.
- **Standalone e2e shell scripts** (the Phase-5 precedent) — rejected: Linux-only,
  unreportable, not promotable to a gate.
- **Active GitHub-hosted nightly now** — rejected: repo CI is deliberately
  disabled; a scheduled job around a disabled CI is incoherent, and hosted-runner
  variance would force meaningless multipliers.

## Consequences

### Positive
- The gate exists today and already blocks release for measured reasons (F75,
  F77) rather than aspirational ones.
- One code path smoke-to-full means CI exercises exactly what the release ritual
  runs.

### Negative
- Full-profile runs take hours and ~91 GB of fixture disk; the ritual is manual
  until a release workflow consumes the exit code.

### Neutral
- Scenario budgets live in code beside their measured bases; `docs/soak.md` is
  the calibration ledger, mirroring `docs/benchmarks.md`.

## References

- Archive: openspec/changes/archive/2026-08-08-phase-7-soak-release-gate/
- Specs: openspec/specs/soak-suite/spec.md, openspec/specs/soak-release-gate/spec.md
