## 1. Diagnose (Phase D)

- [x] 1.1 Rebuild release `helm-cli` with `dev-fixtures`; run solo `soak copy-tree --profile full --check` on quiet disk (fixture outside a path that `cargo clean` deletes mid-run); record ratio, mechanism, provenance
- [x] 1.2 If ratio &lt; 0.95, add a narrow layer-timing harness for the same large-file set: raw CFR (or equivalent), `LocalProvider::fast_copy`, op-queue copy; record per-path seconds
- [x] 1.3 Rank root cause from harness evidence; if first full run looks like noise (~0.95), run a second solo full copy-tree before coding

## 2. Fix (Phase F)

- [x] 2.1 Implement the minimal fix in the implicated layer only (`local_fast_copy` and/or ops runner fast path; soak timing only if measurement proven unfair); never change `NATIVE_RATIO_BUDGET`
- [x] 2.2 Add/adjust regression tests for the fix (segment cancel / staged publish / path-taken as applicable)

## 3. Product loop and docs

- [x] 3.1 Confirm smoke `soak copy-tree --profile smoke --check` still passes
- [x] 3.2 Confirm full `soak copy-tree --profile full --check` passes; update `docs/soak.md` calibration; resolve F79
- [x] 3.3 Product-loop acceptance: green `forge e2e run` for this change’s spine row(s)
