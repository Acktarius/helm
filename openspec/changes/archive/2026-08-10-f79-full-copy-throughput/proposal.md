## Why

Full-profile `soak copy-tree --check` is the release gate (ADR-0063). After
`copy-tree-disk-diet` the disk preflight finally accepts commodity hosts, but the
gated large-file ratio measured **0.851 vs 0.95** on TestPC (finding F79,
`CopyFileRange`, ~10 GB / 99 files). Smoke was green post-F75; full scale is
still red. ADR-0064 forbids lowering the floor — the gap must be diagnosed and
fixed.

## What Changes

- Reproduce F79 with a solo full-profile `soak copy-tree --check` on a quiet disk.
- Add a narrow layer-timing harness (raw CFR / `LocalProvider::fast_copy` /
  op-queue) against the same large-file set if the ratio stays below 0.95.
- Fix only the layer the evidence implicates (`local_fast_copy`, ops runner, or
  soak measurement if proven unfair) until full-profile gated ratio ≥ 0.95.
- Keep `NATIVE_RATIO_BUDGET` at **0.95**; update `docs/soak.md` calibration;
  resolve F79 when green. Smoke must remain green.

## Capabilities

### New Capabilities

_(none)_

### Modified Capabilities

- `local-provider`: full-profile soak-scale large-file fast copy SHALL meet the
  existing ≥0.95 native ratio on the calibration host without weakening the
  staged-publish / cancel-within-segment contracts (F79).
- `operation-engine`: when diagnose implicates queue/ceremony on an already-
  successful fast path, the copy item path SHALL shed that overhead while
  preserving pause/cancel/progress and silent single fallback.
- `soak-scenarios`: product-loop / calibration for full-profile copy-tree after
  F79; budget and FAIL semantics unchanged unless measurement is proven unfair.

## Impact

- Likely: `crates/helm-vfs` (`local_fast_copy.rs`), possibly `crates/helm-ops`
  (`runner.rs` fast-path), `apps/helm-cli` soak/diag helpers, `docs/soak.md`.
- No CLI flag changes for the release path; no budget constant change.
- Release gate: full-profile copy-tree can go green on TestPC once F79
  closes (watch/nav already green on the diet-binary run).


## Decision record

This change is recorded as ADR-0067 (`docs/adr/0067-counterbalanced-copy-throughput-acceptance.md`).
