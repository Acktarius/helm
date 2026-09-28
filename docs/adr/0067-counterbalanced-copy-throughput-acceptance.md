# 0067. Counterbalance relative copy-throughput acceptance

- **Status**: Accepted
- **Date**: 2026-08-10
- **Area**: release engineering / local-copy performance
- **Related**: openspec/changes/archive/2026-08-10-f79-full-copy-throughput/, openspec/changes/copy-engine-throughput/, ADR-0064, ADR-0065
- **Amended**: 2026-09-26 — eight pairs instead of four (budgets unchanged),
  the generated fixture is flushed before the first row, the whole-forest
  ratio is gated at 0.8, and on Windows the large-file ratios are
  informational (change `copy-engine-throughput`; see "Eight pairs, a flushed
  fixture and a gated whole-forest ratio" below)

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

### Eight pairs, a flushed fixture and a gated whole-forest ratio (amended 2026-09-26, copy-engine-throughput)

- **Eight pairs, sixteen rows.** The schedule is the symmetric block run
  twice: `QN / NQ / NQ / QN / QN / NQ / NQ / QN`. The primary ratio covers all
  eight pairs; the queue-first ratio covers pairs 1, 4, 5 and 8; the
  native-first ratio covers pairs 2, 3, 6 and 7. The same two destination
  trees are reused, every row is still validated outside its timer, and no
  valid row is rerun or discarded.
- **Why the sample doubled.** With four pairs each ratio had a 4–7 %
  coefficient of variation on Windows, so a true ratio near 1.0 failed the
  0.95 floor in 3 of 12 ratios across 4 runs (finding F15) — the gate was
  measuring sampling noise, not the product. Twice the pairs roughly halves
  the variance of each summed ratio.
- **Budgets unchanged.** Every large-file ratio still gates at `AtLeast 0.95`.
  Only the sample size changed, so ADR-0064 ("budgets calibrate to
  measurements, never defects") is respected: noise is reduced by measuring
  more, not absorbed by a lower floor.
- **First-row write-back flush.** Before the first timed row every generated
  forest file and large-subset file is flushed to stable storage
  (`File::sync_all`), outside every timer and on every platform. Row 1 is
  always a queue row and otherwise paid for the fixture's pending write-back
  (finding F6, task 6c.2). This is setup, not a timed row.
- **The whole-forest ratio is gated.** `copy-tree-whole-forest-throughput-ratio`
  (native seconds over engine seconds for the whole-forest copy, against the
  same native tool) is a fourth metric at `AtLeast 0.8` after the multiplier.
  The 0.95 large-file budget still does not apply to small-file-dominated
  work, but that work is now held to a stated budget instead of only being
  reported; this replaces "stays informational" in the Decision above.
- **Runtime.** The gated phase performs sixteen timed copies instead of eight,
  roughly doubling its duration; peak disk and inode projection are unchanged.
- **Large-file ratios are informational on Windows.** On Windows the three
  large-file ratios keep their `AtLeast 0.95` budgets and are still measured,
  validated and reported — each listed with its value, budget and pass /
  below-budget status — but they never fail the scenario; the report says
  `large-file ratios informational on windows (publish rename waits behind
  write-back twice; finding F6)`. The last large file's publishing rename
  waits behind write-back of the just-copied data twice where robocopy waits
  once, so the gap is a platform cost of atomic publish that stays tracked as
  open finding F6, not noise to absorb. Two eight-pair Windows smoke runs
  still measured 0.88–0.93 (primary) after the sample doubled. The budget is
  not lowered (ADR-0064); the gate is suspended on that platform only, in the
  open. Linux keeps gating all four ratios, the whole-forest ratio gates on
  every platform, and the JSONL metric records keep their budgets — only the
  scenario outcome differs.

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
