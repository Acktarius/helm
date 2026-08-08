# 0064. Gate budgets calibrate to measurements, never to defects

- **Status**: Accepted
- **Date**: 2026-08-08
- **Area**: release engineering / performance discipline
- **Related**: openspec/changes/archive/2026-08-08-phase-7-soak-release-gate/, ADR-0063, ADR-0008

## Context

The soak suite's first real runs immediately measured three uncomfortable truths:
engine large-file copy reaches ~20% of native `cp` (F75, the Phase-3-deferred
fast-path work), the watch pipeline retains ~343 B per event under sustained
storms (F77), and two of this change's own first-draft gates were miscalibrated
in ways that would have hidden defects — a ratio-to-baseline memory gate whose
verdict flipped with process context, and an unpaced storm running 17× its spec
target. Every one of these invited the same easy exit: widen the budget until
green.

## Decision

A gate budget may change only on a documented measured basis — runs recorded
with provenance, extrapolation reasoning, and headroom stated in code and in
`docs/soak.md` — and never to absorb a known defect. A gate that correctly
detects a real deficit stays red-by-design, with the finding recorded and the
red state documented at the gate, until the defect is fixed (F75: copy-tree's
0.95 floor untouched; F77: watch-storm's 128 MiB full budget untouched).
Memory-growth gates are absolute bytes, not ratios to baseline RSS, because a
ratio's verdict depends on what ran earlier in the process; generators pace to
their spec target so budgets describe the target regime; achieved rates are
measured and recorded, never assumed.

## Alternatives considered

- **Calibrate budgets to whatever the host measures** (regression-only gating) —
  rejected for spec'd budgets: it converts a defect into a baseline and the gate
  stops asserting the architecture's own numbers.
- **Skip red scenarios until fixed** — rejected: SKIPPED is reserved for unmet
  preconditions; a defect reported as a skip is a false green.

## Consequences

### Positive
- The suite caught and forced in-change fixes for two core bugs (F73 debounce
  starvation, F76 unbounded history) and keeps two more (F75, F77) mechanically
  blocking release instead of quietly absorbed.

### Negative
- `soak all` stays red for as long as known deficits live, which demands
  discipline about reading the report rather than the exit code alone.

### Neutral
- Red-by-design states are user-approved, recorded as findings, and named in
  `docs/soak.md`, `spine.json`, and the tasks record, so a red gate is always
  attributable.

## References

- Archive: openspec/changes/archive/2026-08-08-phase-7-soak-release-gate/
- Findings: F73–F77 in `.forge/findings.jsonl`
- Calibration ledger: docs/soak.md
