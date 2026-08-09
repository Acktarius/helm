## Context

`soak copy-tree` runs two sequential measurement pairs under one fixture root:

1. Gated large-file subset (engine then native) — §3 release gate
2. Whole forest (engine then native) — informational ratio + verify on engine dest

Today `projected_requirement` sums 3× whole-forest trees plus 3× large-only trees as if they all lived concurrently for the whole run, then `fixture::preflight` multiplies by 2. Full profile therefore demands ~133 GB free while peak real usage is closer to one forest plus two large destinations (or three whole forests after cleanup). Docs still cite an older ~45 GB / ~91 GB figure from a prior size mix.

Constraints: ADR-0064 (do not loosen 0.95 onto host convenience); soak-suite SKIPPED-on-shortfall with 2× headroom stays; profiles select scale only.

## Goals / Non-Goals

**Goals:**

- Same assertions, metrics, profiles, and size mix
- Honest peak-concurrent disk/inode projection
- Free large-subset scratch trees after the gated pair so the whole-forest phase does not stack on them
- Update soak docs so operators know the real free-disk ask

**Non-Goals:**

- Changing `HEADROOM_MULTIPLIER` (still 2×)
- Deleting the informational whole-forest native destination early (approach 2)
- Shrinking entry counts or large-file size mix
- Softening the 0.95 large-file throughput floor
- Changing other soak scenarios’ projections

## Decisions

1. **Cleanup after gated pair** — After large-file timings and the fast-copy mechanism probe, recursively remove `source-large-subset`, `engine-copy-large`, and `native-baseline-large` before starting the whole-forest pair. Rationale: those trees are only needed for the gated measurement; keeping them is pure disk waste. Alternative rejected: leave trees for `--keep` forensics of the gated pair — `--keep` still preserves source + whole-forest copies; gated intermediates are reproducible from source.

2. **Projection = max(phase peaks)** — Define:
   - `per_tree` / `large_only` as today (expected-value size mix)
   - gated peak bytes = `per_tree + 3 × large_only` (source + subset-source worst-case full copy + two large dests)
   - whole peak bytes = `3 × per_tree` (source + engine + native)
   - project `max(gated, whole)` (same structure for inodes)
   
   Rationale: matches sequential lifecycle after cleanup. Alternative rejected: assume hardlinks always succeed for subset source (under-projects when hardlink fails and falls back to `std::fs::copy`). Alternative rejected: drop 2× headroom (suite contract).

3. **Keep within-pair concurrency** — Engine and native destinations for a given pair still coexist while that pair runs (fair quiet-disk comparison; no mid-pair delete). Only cross-phase teardown changes.

## Risks / Trade-offs

- **[Risk]** Cleanup fails mid-remove → leftover disk + confusing state → **Mitigation:** treat remove errors as scenario FAIL with path context; `FixtureRoot` Drop still clears the whole root when not `--keep`.
- **[Risk]** Docs drift again when size mix changes → **Mitigation:** docs cite formula / “see `projected_requirement`” plus approximate GB for current mix; unit test locks the peak-max math.
- **[Trade-off]** Conservative subset-source full-byte budget keeps full-profile headroom (~80 GB class) higher than hardlink-actual (~70 GB); acceptable vs under-projecting.

## Migration Plan

No migration. Ship code + docs; re-run `soak copy-tree --profile full --check` on hosts previously SKIPPED for disk.

## Open Questions

None — approach 1 approved.
