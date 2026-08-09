## 1. Projection math

- [x] 1.1 Add a failing unit test that `projected_requirement` equals `max(gated_peak, whole_peak)` (gated = per_tree + 3×large_only; whole = 3×per_tree), not `3×per_tree + 3×large_only`
- [x] 1.2 Implement peak-concurrent `projected_requirement` and update its module docs to match the design

## 2. Phase cleanup

- [x] 2.1 Extract or add a helper that removes the three large-subset scratch paths; call it after the gated pair + mechanism probe and before the whole-forest engine copy
- [x] 2.2 Add a test (unit with temp dirs, or scenario-level micro profile) proving those paths are gone before whole-forest copy starts; cleanup failure FAILS the scenario with context

## 3. Docs and product loop

- [x] 3.1 Update `docs/soak.md` full-profile copy-tree disk/headroom numbers and prose to the new peak projection (keep 2× headroom wording)
- [x] 3.2 Product loop: `cargo test -p helm-cli --features dev-fixtures copy_tree` (narrow); record that full-profile disk ask now fits hosts with ~80+ GB free (optional smoke `soak copy-tree --profile smoke --check` if cheap)

### Evidence (3.2)

- Formula (full `ForestSpec` via smoke/full params + `with_size_mix`): peak = max(gated, whole) = **39.407 GiB** (gated wins); 2× preflight ask = **78.814 GiB** → docs ~39.4 / ~78.8 GB; fits hosts with ~80+ GB free.
- `cargo test -p helm-cli --features dev-fixtures copy_tree` → **exit 0** (17 unit + 1 integration `soak_copy_tree` passed).
- Smoke `soak copy-tree --profile smoke --check`: **deferred** — concurrent `soak all --profile full` already running (fixture dir under `target/soak-full-2026-08-09/`); free disk (~98 GiB) would cover smoke’s ~7.9 GiB ask, but avoided I/O contention with the full gate.
