# Proposal: phase-7-soak-release-gate

## Why

The MVP exit criteria demand "zero known data-loss bugs" and budgets that hold under
real load, but every soak-scale proof in the plan — 1M-file tree copy, watch storms,
navigation leak detection, hours-long remote transfers — is aspirational text
(ARCHITECTURE.md §8.2's nightly tier has zero implementation). This is the last
feature-shaped gap before the MVP release tail; packaging and release work will
consume this gate's exit code.

## What Changes

- New `helm-cli soak` subcommand family behind the `dev-fixtures` feature (same
  placement and `--check` idiom as `bench`, ADR-0008): `copy-tree`, `watch-storm`,
  `nav-leak`, `remote-transfer`, and `all`. Exit code is the gate; budgets scale by
  `HELM_SOAK_MULTIPLIER`; every scenario takes `--profile smoke|full` on one code
  path (smoke = minutes/CI-able, full = release-gate scale: 1M entries, sustained
  storm, 10k navigations, hours of transfer).
- `helm-testkit` gains a nested/size-distributed stress **forest** generator
  (existing flat generator stays as-is for `bench`) and a cross-platform **RSS
  probe**.
- Scenario outcomes distinguish FAIL from SKIPPED (unmet preconditions: disk-space
  guard, platform probe) with distinct exit codes; `soak all` fails on any FAIL and
  reports skips loudly. Watcher-init failure in watch-storm is a FAIL, not a skip
  (the F48 silent-dead-watcher mode is what the scenario exists to catch).
- Machine-readable JSONL run report (`--report`): metrics, budgets, multiplier,
  profile, pass/fail, host provenance — the artifact a nightly workflow uploads and
  the release checklist references.
- New `.github/workflows/soak.yml` with cron + `workflow_dispatch` triggers running
  `soak all --profile smoke`; committed but informational until repo CI is
  re-enabled (CI has been `workflow_dispatch`-only since 2026-07-30).
- New `docs/soak.md`: calibration record (mirrors `docs/benchmarks.md`) plus the
  release rule — a release tag requires a green
  `helm-cli soak all --profile full --check` on reference hardware, recorded there.
- Fixture teardown is Drop-guarded with `--keep` opt-out (a panic must not strand a
  1M-file tree).

## Capabilities

### New Capabilities

- `soak-suite`: the `helm-cli soak` command family — scenario semantics, profiles,
  check/exit contract, multiplier, JSONL reporting, FAIL/SKIPPED distinction.
- `soak-scenarios`: the four scenario behaviors and their budgets — copy-tree
  (real op-queue copy of a generated forest, throughput ≥95% of same-run `cp`
  baseline, hash-sample verification), watch-storm (sustained event rate, liveness/
  boundedness/recovery assertions), nav-leak (headless navigation loop, relative
  RSS-growth bound), remote-transfer (SFTP fixture, timer-driven disconnects,
  duration-driven, hash verification).
- `soak-release-gate`: the promotion contract — nightly workflow shape, report
  artifact, calibration record, and the release rule consuming the exit code.

### Modified Capabilities

- `fake-vfs-harness`: `helm-testkit` grows the stress forest generator and RSS probe
  as documented testkit surfaces (requirement-level addition to the harness
  capability).

## Impact

- `apps/helm-cli` (new `soak` module, `dev-fixtures`-gated; no default-build change).
- `crates/helm-testkit` (stress.rs extension, new memory probe module).
- Uses existing: operation engine (`helm-ops`), watch backend, SFTP fixture +
  reconnect (`helm-vfs`, ADR-0036), `TestClock`/fault scheduler where applicable.
- `.github/workflows/soak.yml` (new file; first `upload-artifact` use in the repo).
- `docs/soak.md` (new), `docs/MVP-PLAN.md` Soak bullet flips on completion.
- No core/product API changes; P2 untouched (everything headless).

## Decision record

This change is recorded as ADR-0063 (docs/adr/0063-soak-gate-exit-code-release-contract.md) and ADR-0064 (docs/adr/0064-budgets-calibrate-to-measurements-never-defects.md).
