# 0008. Benchmark budgets gate CI at budget × runner multiplier

- **Status**: Accepted
- **Date**: 2026-07-26
- **Area**: CI / performance (P1)
- **Related**: openspec/changes/archive/2026-07-26-phase-1-vfs-listing/

## Context

P1 makes performance budgets regression tests — a violation should fail CI like a failing
assertion. But shared CI runners are 2–3× slower than reference hardware and highly
variable, so a gate at the strict §3 numbers would go red for reasons unrelated to the
change under test.

## Decision

`helm-cli bench --check` **fails CI as a hard error** when a measurement exceeds
**budget × `HELM_BENCH_MULTIPLIER`** (≈ 3 on shared runners). The strict budgets are
verified by hand on reference hardware at each phase exit and recorded in
[benchmarks.md](../benchmarks.md). Criterion runs in CI as a **smoke gate only** and
enforces nothing on its own.

## Alternatives considered

- **Strict budgets enforced on CI** — rejected: a flaky red benchmark job trains everyone
  to ignore it, which is strictly worse than a loose gate that is always meaningful.
- **Trend reporting without a gate** — rejected: no teeth; nothing ever fails, so nothing
  ever gets fixed.
- **Chosen — multiplied hard gate plus manual strict calibration.**

## Consequences

### Positive
- Catches order-of-magnitude regressions reliably and is not flaky, so a red benchmark job
  means a real problem.

### Negative — known and deliberate
- A genuine ~2× regression **can hide under the multiplier**. There is also **no Criterion
  trend history** — CI does not use `--save-baseline`/`--baseline` — so nothing automated
  watches for drift between calibrations. Detection depends on manual re-calibration at
  phase exits. `benchmarks.md` states this plainly rather than implying a tighter gate
  than exists; closing it means adding baseline persistence, not tightening the number.

### Neutral
- The multiplier is env-tunable per runner class; changing it is a docs + CI edit, not an
  architectural change.

## References

- Archive: `openspec/changes/archive/2026-07-26-phase-1-vfs-listing/`
- Specs: `openspec/specs/ci-reliability/`
- [ARCHITECTURE.md](../ARCHITECTURE.md) §3, [benchmarks.md](../benchmarks.md)
