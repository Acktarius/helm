# Tasks: f75-local-copy-fast-path

## 1. Provider contract

- [x] 1.1 Add the optional fast-copy operation to `VfsProvider` (default unsupported) + the `Capabilities` advertisement; mounted facade stays path-honest; typed fallback signal (EXDEV/unsupported/runtime) distinct from errors
- [x] 1.2 Testkit: FakeVfs stays generic-only; add the path-taken observation knob (which path ran per item) with a unit test proving FakeVfs never negotiates fast copy

## 2. LocalProvider implementation

- [x] 2.1 Linux `copy_file_range` segment loop into the staged artefact (reflink/FICLONE attempt first on same-fs), mechanism reported; unit tests: staged-then-atomic-publish, interruption leaves no partial destination, EXDEV → typed fallback
- [x] 2.2 macOS `clonefile`/`copyfile` and Windows `CopyFileExW` cfg branches, same segment/staging semantics (compile-checked cross-target; conformance runs where the OS does)
- [x] 2.3 Extend the vfs-write conformance suite: staged/atomic assertions run against the fast path wherever advertised; write-tagging honored or the platform does not advertise

## 3. Engine negotiation

- [x] 3.1 Per-item negotiation in the copy path: same provider + capability → fast path, else generic; silent single fallback on the typed signal; TDD with the path-taken knob (negotiates, falls back once, never retries fast for that item)
- [x] 3.2 Control/progress on the fast path: control checked per segment (pause + cancel bounded-delay tests on a large fixture), per-job progress advances with segment granularity; cancellation cleanup identical to generic (no orphan beyond staged cleanup)
- [x] 3.3 Fault-injection regression net: full helm-ops fault suites green, proving generic-path semantics untouched

## 4. Calibration and closure

- [x] 4.1 Benchmark the segment size on the calibration host (throughput vs cancel latency), record the measured basis in module docs; measure reflink-vs-range-copy and record which mechanism the soak scenario reports
- [x] 4.2 Acceptance: `soak copy-tree --profile smoke --check` large-file ratio ≥ 0.95 green on the calibration host (0.95 floor unmoved, ADR-0064); whole-forest informational ratio recorded (F74 expected improved, stays ungated); update `docs/soak.md` calibration entry; resolve finding F75
- [x] 4.3 Spine + product loop: spine rows (provider fast copy, engine negotiation — runtime owners named); e2e.json steps driving a real fast-path copy + a forced-fallback copy through the real binary with path-taken assertions; `forge e2e run` green
- [x] 4.4 Docs: ARCHITECTURE §3 copy budget row annotated as measured-green; MVP-PLAN Phase-3 "fast paths deferred" note closed with a pointer to this change
