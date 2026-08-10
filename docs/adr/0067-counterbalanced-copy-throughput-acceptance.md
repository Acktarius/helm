# 0067. Counterbalance relative copy-throughput acceptance

- **Status**: Accepted
- **Date**: 2026-08-10
- **Area**: release engineering / local-copy performance
- **Related**: openspec/changes/archive/2026-08-10-f79-full-copy-throughput/, ADR-0064, ADR-0065

## Context

The full-profile copy-tree gate compares Helm's real operation queue with the
platform native copy tool over the same large-file subset. A single fixed
queue-then-native pair proved sensitive to cache, writeback, and measurement
order: the retained provider improvement passed a four-pair counterbalanced
experiment near native speed, yet a later one-pair run reported a false red.
ADR-0064 forbids lowering the 0.95 floor to absorb either a defect or noisy
measurement, so the acceptance method itself must separate product performance
from order effects.

## Decision

The gated large-file phase uses four fixed real queue/native pairs in order
`QN / NQ / NQ / QN`. Every row resets its reused destination, uses the same
source and byte count, receives the platform's disclosed cache treatment, and
is validated outside its timer. Valid rows are never rerun or discarded.

Three equal-work ratios independently gate at the unchanged 0.95 floor:

1. `copy-tree-large-file-throughput-ratio` is
   `sum(all native seconds) / sum(all queue seconds)`.
2. `copy-tree-large-file-queue-first-throughput-ratio` applies the same formula
   to pairs 1 and 4.
3. `copy-tree-large-file-native-first-throughput-ratio` applies it to pairs 2
   and 3.

Any red metric fails `--check`. Unix runs require successful `sync` before each
row; other platforms disclose that it is unavailable. Page cache is not
dropped. The later whole-forest ratio stays informational because the
architecture's 0.95 budget covers large-file throughput, not small-file queue
ceremony. The Linux sequential-advice optimization that resolved F79 remains an
implementation detail under ADR-0065, not part of this measurement decision.

## Alternatives considered

- **One fixed queue-then-native pair** — rejected because one order/state sample
  can false-red a materially improved product.
- **Repeat until green or discard outliers** — rejected as cherry-picking; every
  valid predeclared row must count.
- **Mean of per-pair ratios** — rejected because it weights unequal durations
  incorrectly; equal-work summed seconds preserve the aggregate throughput
  comparison.
- **Drop the OS page cache** — rejected as privileged, disruptive, and not
  portable across release hosts. Counterbalancing measures both order groups
  while disclosing the cache treatment.
- **Lower the 0.95 budget** — rejected by ADR-0064; measurement fairness cannot
  become budget relaxation.

## Consequences

### Positive

- The release gate distinguishes order bias from a provider/queue regression.
- Both order groups must be independently healthy; a strong group cannot hide a
  weak one.
- Stable primary metric naming preserves existing report consumers while the
  two group metrics make the stricter verdict explicit.

### Negative

- The gated subset performs eight timed copies instead of two, increasing full
  release-gate duration.
- A host with persistent asymmetric order effects can still fail even when the
  aggregate passes; this is deliberate fail-closed behavior.

### Neutral

- Four pairs reuse two destination trees, so lifetime work increases without
  increasing peak disk or inode projection.
- Whole-forest small-file performance remains visible but ungated.

## References

- Archive: openspec/changes/archive/2026-08-10-f79-full-copy-throughput/
- Capability spec: openspec/specs/soak-scenarios/spec.md
- Calibration ledger: docs/soak.md
- Budget discipline: ADR-0064
- Provider fast-copy boundary: ADR-0065
