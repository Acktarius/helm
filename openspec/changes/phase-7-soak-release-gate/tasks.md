# Tasks: phase-7-soak-release-gate

## 1. Testkit foundations

- [x] 1.1 Add `ForestSpec` + `materialize_stress_forest` to `helm-testkit::stress` (entry count, depth, fanout, seeded size distribution; deterministic per seed) with unit tests for determinism, count/depth/fanout bounds, and size mix; leave `materialize_stress_tree` untouched
- [x] 1.2 Add `helm-testkit::memory` RSS probe: Linux `/proc/self/status` VmRSS, macOS `task_info`, Windows `GetProcessMemoryInfo`, typed `ProbeUnavailable` error; unit test proves monotone increase around a held allocation and typed error on unsupported paths

## 2. Soak harness and report

- [x] 2.1 Create `apps/helm-cli` `soak` module behind `dev-fixtures`: subcommand parsing (`copy-tree|watch-storm|nav-leak|remote-transfer|all`), `--check`, `--profile smoke|full`, `--report <path>`, `--keep`, `HELM_SOAK_MULTIPLIER`, PASS/FAIL/SKIPPED outcomes with distinct exit codes
- [x] 2.2 Implement the JSONL report writer (scenario id, profile, outcome, metrics with budgets + multiplier, host provenance: hostname/OS/rustc/commit) with a schema round-trip unit test
- [x] 2.3 Implement the guarded fixture root (tempdir + Drop guard honoring `--keep`) and the disk/inode preflight guard producing SKIPPED with the shortfall named; tests cover panic-cleanup and the guard refusing under-provisioned targets

## 3. copy-tree scenario

- [x] 3.1 Implement forest generation + native-baseline copy (`cp -r`/platform equivalent, tool recorded) + operation-engine copy with throughput measurement; smoke profile 100k entries
- [x] 3.2 Implement verification: destination entry count + seeded ~1/1000 sha256 sample; FAIL paths name the achieved ratio or mismatched path
- [x] 3.3 Micro-profile integration test proving the FAIL path: budget forced to an unachievable ratio → non-zero exit naming the throughput metric; corrupt-one-file → verification FAIL

## 4. watch-storm scenario

- [x] 4.1 Implement the storm driver (create/modify/rename/delete churn loop targeting 10k events/s, tmpfs when available, achieved rate measured) against the real watch backend with liveness sampling during the storm
- [x] 4.2 Implement boundedness (RSS + pipeline depth sampling) and recovery (post-storm marker event deadline) assertions; watcher-init failure or mid-storm delivery stop is FAIL with the typed reason
- [x] 4.3 Micro-profile integration test proving the FAIL path (marker deadline forced to zero → recovery FAIL named) and that achieved-rate shortfall alone does not fail the run
- [x] 4.4 Fix the helm-core watch_worker_loop trailing-edge debounce starvation the storm exposed (F73): add a MAX_BATCH_AGE flush backstop mirroring the enumeration worker's existing pattern in the same file, with a red/green test proving sustained sub-debounce-spacing events still deliver ListingUpdated; then prove soak watch-storm's full-throttle micro storm passes liveness

## 5. nav-leak scenario

- [ ] 5.1 Implement the headless navigation loop (workspace command surface, prepared directory set including a stress forest root; smoke 1k / full 10k iterations) with RSS sampling per iteration window
- [ ] 5.2 Implement warm-up window (first 20%) + linear-fit slope gate (<10% projected growth × multiplier), absolute RSS percentiles reported informationally; probe-unavailable → SKIPPED
- [ ] 5.3 Micro-profile integration test proving the FAIL path (deliberate growing retention → slope FAIL with fitted numbers) and SKIPPED on a stubbed unavailable probe

## 6. remote-transfer scenario

- [ ] 6.1 Implement the duration-driven SFTP workload: embedded fixture, generated payload cycling through the operation queue, timer-driven `disconnect_clients()` cadence; smoke ~2 min / full `--duration` default 2h
- [ ] 6.2 Implement end-of-run verification (sha256 of every transferred file) and the no-stalled-job / no-error-accumulation assertions naming job and phase on failure
- [ ] 6.3 Micro-profile integration test proving the FAIL path (fixture kept disconnected past the progress deadline → stalled-job FAIL naming the phase)

## 7. Workflow, docs, closure

- [ ] 7.1 Add `.github/workflows/soak.yml` (cron + `workflow_dispatch`, smoke profile, JSONL report uploaded via `upload-artifact`, same re-enable gate convention as `ci.yml`)
- [ ] 7.2 Write `docs/soak.md`: scenario budgets with §3/§8.2 anchors, multiplier discipline, smoke/full parameter sets, how-to-run, and the release rule (green full-profile run on reference hardware precedes a release tag)
- [ ] 7.3 Run `soak all --profile smoke --check` green on this host; record the run's JSONL in the session as tier-2 evidence
- [ ] 7.4 Run `soak all --profile full --check` on this host (hours); add the dated calibration entry + provenance to `docs/soak.md`; flip MVP-PLAN's Soak bullet to Shipped referencing it
- [ ] 7.5 Spine + product loop: write `spine.json` rows for the four scenarios' runtime owners and an `e2e.json` whose steps execute the smoke suite through the real binary (`forge e2e run` green)
