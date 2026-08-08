# Design: phase-7-soak-release-gate

## Context

Every soak-scale proof in MVP-PLAN's Soak bullet is unimplemented: the stress
generator (`crates/helm-testkit/src/stress.rs`) tops out at flat/zero-byte 100k-entry
trees; there is no RSS measurement anywhere; CI has no cron trigger and is
`workflow_dispatch`-only (disabled 2026-07-30); there is no release workflow to gate.
What does exist and is reusable: the `bench --check` budget-gate idiom
(budget × multiplier, ADR-0008; `apps/helm-cli/src/lib.rs` `run_bench`), the
`fake_vfs/faults.rs` scheduler (Fail/ShortWrite/Delay/Hang/Abandon), the SFTP
embedded fixture with deterministic `disconnect_clients()` and offset-resume
reconnect (ADR-0036), and the relative-baseline-with-tolerance pattern
(`check-perf-baseline.mjs`). Full design rationale and the user-approved decision
list live in the Forge session
(`.forge/sessions/20260807T133623Z-mvp-soak-release-gate-deb3c8/brainstorm/`).

## Goals / Non-Goals

**Goals:**

- A headless, exit-code-driven soak gate (`helm-cli soak … --check`) covering the
  four MVP scenarios, runnable on a developer machine today and in CI when it
  re-enables.
- One code path per scenario with `--profile smoke|full` parameter sets.
- Honest outcomes: FAIL vs SKIPPED distinct; achieved rates recorded, not assumed;
  fail paths themselves tested.
- Calibration + release rule recorded in `docs/soak.md`; nightly workflow committed.

**Non-Goals:**

- Re-enabling PR/push CI (separate, recorded decision in `ci.yml`).
- SMB (no provider exists), desktop-window/webview memory soak, the R9 hardware
  matrix, the release/packaging workflow itself (next MVP bullet — it consumes this
  gate).

## Decisions

1. **`helm-cli soak` family behind `dev-fixtures`, not `bench` extension or shell
   scripts.** `bench` is a min-of-3-samples microbench — wrong shape for duration
   runs, growth curves, and event storms; shell scripts (the Phase-5 e2e precedent)
   are Linux-only and cannot be a promotable gate. The `soak` module mirrors
   `bench`'s placement, `--check` contract, and `HELM_SOAK_MULTIPLIER` (own knob —
   soak tolerances are wider than microbench ones).
2. **Profiles over suites.** `--profile smoke|full` selects a parameter set
   (entries, duration, iteration count, disconnect cadence); assertions and code are
   identical. Smoke is the CI face; full is the release gate.
3. **copy-tree budget is self-relative** (aggregate throughput ≥95% of a same-run
   `cp -r`/platform-equivalent baseline over the same generated forest), per §3's own
   definition — disk speed cancels out, so the number is portable across hosts.
   Verification is entry-count plus seeded ~1/1000 content-hash sampling (hashing 1M
   files fully would dominate the run).
4. **Forest generator is new API, flat generator untouched.**
   `materialize_stress_forest(dir, ForestSpec)` (entry count, depth, fanout, seeded
   size distribution: mostly small, some multi-MB). `bench` keeps
   `materialize_stress_tree` exactly as-is so its calibrated numbers stay comparable.
5. **nav-leak gates on relative growth, not absolute RSS.** Warm-up = first 20% of
   iterations; linear-fit slope over the remainder must project <10% growth for the
   full run. Absolute RSS is reported informationally (§3's idle-memory budget
   includes the webview, invisible headless). RSS probe lives in `helm-testkit`:
   `/proc/self/status` VmRSS on Linux, `task_info`/`GetProcessMemoryInfo` shims on
   macOS/Windows; probe-unavailable → scenario SKIPPED (never a silent pass).
6. **watch-storm asserts liveness, boundedness, recovery — and watcher-init failure
   is FAIL.** A storm scenario that skips when the watcher can't start would bless
   exactly the F48 silent-dead-watcher mode it exists to catch. Achieved events/s is
   measured and recorded; a runner that can't reach 10k/s reports what it achieved
   rather than lying. Churn set on tmpfs where available (tmpfs absent → recorded in
   the report, not a skip — the scenario still runs at reduced rate).
7. **remote-transfer uses the embedded SFTP fixture with timer-driven
   `disconnect_clients()`** (no signals — deterministic and cross-platform), payload
   cycling under `--duration` (full default 2h), sha256 of every transferred file at
   end, and no-stalled-job/no-error-accumulation assertions over the whole run.
8. **Outcomes: PASS / FAIL / SKIPPED with distinct exit codes.** SKIPPED only for
   unmet preconditions (disk-space guard: 2× projected bytes + inode headroom;
   platform probe absent). `soak all` aggregates: any FAIL → non-zero; skips listed
   loudly in the report and stderr.
9. **JSONL report** (`--report <path>`, one line per scenario): metrics, budget,
   multiplier, profile, outcome, host provenance (hostname, OS, rustc, commit).
   Same provenance discipline as the perf baseline (a soft runner's numbers must
   not masquerade as hardware evidence).
10. **`soak.yml` ships with cron + dispatch but is informational until CI
    re-enables** — same gate-comment convention `ci.yml` uses. Promotion to release
    gate is procedural now (documented rule in `docs/soak.md`: release tag requires
    a green full-profile run on reference hardware recorded there) and mechanical
    later (the future release workflow consumes the same exit code).
11. **Teardown via tempdir + Drop guards, `--keep` to opt out** (F69 lesson: a
    panicked scenario must not strand a 1M-file tree).

## Risks / Trade-offs

- [Full profile takes hours and real disk] → disk guard refuses under-provisioned
  targets as SKIPPED; smoke profile keeps CI honest; full profile is a deliberate
  release ritual, not a per-PR cost.
- [10k events/s unachievable on slow runners] → measure-and-record achieved rate;
  the budget assertion applies to liveness/boundedness/recovery, with rate reported
  against target so calibration on reference hardware stays meaningful.
- [RSS is noisy; false leak positives] → warm-up window + slope fit over thousands
  of iterations rather than start/end deltas; multiplier applies to the growth
  bound.
- [`cp -r` baseline differs per platform] → platform-equivalent chosen per OS
  (cp / robocopy / cp), recorded in the report; the ratio (not the absolute) is
  gated.
- [Hours-long SFTP soak flaking on fixture quirks rather than product bugs] →
  disconnect cadence is timer-deterministic; every failure names the phase
  (transfer/verify/reconnect) and the job state, so a red run is diagnosable.
- [Suite itself could false-green] → each scenario has a micro-profile integration
  test that forces the FAIL path (budget 0 / poisoned fault rule) and asserts
  non-zero exit naming the metric.

## Migration Plan

Purely additive (new subcommands, new testkit APIs, new workflow file, new docs).
No rollback concerns beyond deleting the additions; `bench` and its calibrated
budgets are untouched.

## Open Questions

None blocking — reference-hardware calibration values for `docs/soak.md` are
produced by the tier-3 full-profile run during implementation, not decided up front.
