## Context

ARCHITECTURE §3 and soak `copy-tree` gate local large-file copy at ≥95% of
native `cp`. F75 landed `LocalProvider::fast_copy` (CFR / FICLONE) and made
**smoke** green. After `copy-tree-disk-diet`, full-profile finally runs on
TestPC but measured **0.851** (F79). The in-flight full soak that recorded
F79 lost its `target/` tree mid-run; evidence lives in `docs/soak.md` and forge
finding F79.

Constraints: ADR-0064 (never lower 0.95 onto a defect), ADR-0065 (fast_copy
shape), ADR-0063 (soak exit code is the release gate).

## Goals / Non-Goals

**Goals:**

- Reproduce F79 with a solo full-profile `soak copy-tree --check`.
- Identify which layer owns the ~15% gap (raw CFR vs `fast_copy` vs op-queue).
- Fix that layer until full gated ratio ≥ 0.95 on TestPC; smoke stays green.
- Record calibration; resolve F79.

**Non-Goals:**

- Lowering `NATIVE_RATIO_BUDGET` or gating whole-forest ratio.
- Multi-OS / multi-host soak proof.
- Reflink-only solutions (stock ext4 has no FICLONE).
- Reworking disk-diet peak projection.

## Decisions

1. **Diagnose before product fix** — Phase D must reproduce and layer-time;
   Phase F only after a stable red (or a proven measurement bug).
   - Alternative: jump to segment-size tuning — rejected without a loop.

2. **Layer timing harness** — same large-file set: (a) raw CFR or soak’s
   native `cp` baseline semantics, (b) `LocalProvider::fast_copy`, (c) engine
   queue copy. Prefer a `dev-fixtures` / soak-diag style helper over permanent
   CLI surface if one-shot is enough; keep if useful for future gates.
   - Alternative: only re-run soak — rejected; does not locate the layer.

3. **Fix the implicated layer only** — surgical change; preserve staged
   publish, segment cancel bounds, silent single fallback.
   - Alternative: harness greenwash — rejected unless D proves unfair timing.

4. **Product loop** — acceptance is full-profile `soak copy-tree --check`
   exit 0 on TestPC (hours, ~80 GB free). Smoke `--check` as regression.

## Risks / Trade-offs

- [Host noise / one-off 0.851] → Mitigation: require a second solo full run
  before coding if the first is within noise of 0.95.
- [Fix helps smoke, hurts cancel latency] → Mitigation: keep segment-bound
  cancel tests; do not remove control checks.
- [Long wall-clock for full copy-tree] → Mitigation: microbench first after
  one confirm repro; full gate once at verify.
- [`target/` deleted under soak again] → Mitigation: fixture/report under a
  non-`target` path or document not to `cargo clean` during soak.

## Migration Plan

No schema/API migration. Land fix on master; update `docs/soak.md`
calibration; resolve F79. Rollback = revert the perf commit; gate returns red.

## Open Questions

- Resolved by Phase D: which layer owns the gap (hypotheses in brainstorm
  notes). Specs cover both local-provider and operation-engine so either fix
  path stays in-contract.
