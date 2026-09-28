# soak-scenarios Specification

## Purpose
TBD - created by archiving change phase-7-soak-release-gate. Update Purpose after archive.

## Requirements

### Requirement: Watch-storm soak proves liveness, boundedness, and recovery
`soak watch-storm` SHALL drive sustained filesystem event traffic (target 10,000
events/s; achieved rate measured and recorded, never assumed) against a directory
watched by the real watch backend, asserting: invalidations continue to arrive
throughout the storm; process RSS and the invalidation pipeline remain bounded; and
after the storm stops, a final marker event is observed within a deadline. Failure
of the watch backend to initialise SHALL be a FAIL, not a skip.

#### Scenario: Dead watcher is a failure
- **WHEN** the watch backend cannot initialise or stops delivering invalidations mid-storm
- **THEN** the scenario FAILs naming the liveness assertion, with the backend's typed reason when available

#### Scenario: Pipeline drains after the storm
- **WHEN** event generation stops and a marker file is created
- **THEN** the marker's invalidation arrives within the recovery deadline

#### Scenario: Achieved rate is recorded honestly
- **WHEN** the host cannot generate the target event rate
- **THEN** the report records the achieved events/s alongside the target rather than failing solely on generation shortfall

### Requirement: Navigation-leak soak bounds memory growth headless
`soak nav-leak` SHALL drive a workspace through repeated navigations (full profile:
10,000; smoke: 1,000) across a prepared directory set using the same command surface
a frontend dispatches, sampling process RSS via the testkit probe. After a warm-up
window of the first 20% of iterations, the linear-fit slope SHALL project an
absolute RSS growth over the full run below a calibrated byte budget (× multiplier).
The budget is absolute, not relative to baseline RSS, because a ratio-to-baseline
gate is context-unstable: the same per-navigation leak passes when earlier
scenarios inflated the process baseline and fails standalone (measured: identical
~7KB/nav slope read as 2.4% in-suite and 28.1% standalone). The growth-to-baseline
ratio and absolute RSS percentiles SHALL be reported informationally. An
unavailable platform probe SHALL yield SKIPPED, never a silent pass.

#### Scenario: Leak-shaped growth fails
- **WHEN** post-warm-up RSS growth projects at or above the absolute byte budget
- **THEN** the scenario FAILs reporting the fitted slope, projected growth in bytes, and sample series summary

#### Scenario: Stable memory passes with report
- **WHEN** projected RSS growth stays under the absolute budget across the run
- **THEN** the scenario PASSes and the report includes warm-up window, slope, projected growth, baseline ratio (informational), and absolute RSS percentiles

#### Scenario: Gate verdict is context-stable
- **WHEN** the scenario runs standalone and as part of `soak all` over the same workload
- **THEN** the gate's verdict is the same in both contexts

### Requirement: Remote-transfer soak proves resumed correctness over hours
`soak remote-transfer` SHALL run a duration-driven transfer workload (full profile
default: 2 hours; smoke: ~2 minutes) against the embedded SFTP fixture through the
operation queue, forcing fixture-side disconnects on a deterministic timer cadence
throughout. At completion every transferred file SHALL be verified by sha256 against
its source, and the scenario SHALL assert that no job remains stalled after the
final reconnect and that queue errors do not accumulate over the run.

#### Scenario: Transfer survives periodic disconnects
- **WHEN** the workload runs for the profile duration with timer-driven disconnects
- **THEN** all transfers complete via reconnect-resume and every destination hash matches its source

#### Scenario: Stalled job after reconnect fails
- **WHEN** a job makes no progress within its deadline after a forced reconnect
- **THEN** the scenario FAILs naming the job and the phase (transfer, verify, reconnect) where progress stopped

### Requirement: Full-profile copy-tree calibration records F79 closure
After closing finding F79, the soak documentation / calibration record SHALL
include a full-profile `copy-tree` row on the calibration host showing a
passing gated large-file ratio (≥ 0.95 at multiplier 1.0) with mechanism and
provenance, without changing the FAIL-when-below-0.95 scenario semantics or
the 0.95 budget constant.

#### Scenario: Calibration names a green full-profile gated ratio
- **WHEN** operators read the soak calibration section after this change ships
- **THEN** there is a recorded full-profile copy-tree pass with gated ratio
  ≥ 0.95 (or an explicit still-red row with named root cause if the gate
  remains blocked — never a silent omission)

#### Scenario: Budget constant unchanged
- **WHEN** full-profile copy-tree `--check` evaluates the large-file metric
- **THEN** the strict budget remains 0.95 (not lowered to absorb F79)

### Requirement: Copy-tree soak gates large-file and whole-forest throughput
`soak copy-tree` SHALL generate the same nested, size-distributed forest for the
full (1,000,000 entries) and smoke (100,000 entries) profiles, copy the
whole forest through the real operation engine (queue, pre-scan, and progress,
not a bypass), and verify its total entry count plus a deterministic
content-hash sample.

Before that whole-forest copy, the gated large-file phase SHALL copy the
forest's multi-megabyte-file subset in eight fixed counterbalanced pairs:
`Q,N / N,Q / N,Q / Q,N / Q,N / N,Q / N,Q / Q,N`, where `Q` is the real operation queue and `N` is the
platform-native recursive copy. Only two destination trees are reset and reused
between rows. On Unix a checked sync completes before every row; other
platforms disclose `platform_sync_unavailable`. The page cache is not dropped.
Each of the sixteen rows SHALL be validated outside its timer for exact
membership and type, every file size, file and byte totals, and a deterministic
hash sample; a valid row is never rerun or discarded.

The stable primary metric
`copy-tree-large-file-throughput-ratio = sum(N seconds) / sum(Q seconds)` SHALL
cover all eight pairs.
`copy-tree-large-file-queue-first-throughput-ratio` SHALL cover pairs 1, 4, 5 and
8, and `copy-tree-large-file-native-first-throughput-ratio` SHALL cover pairs 2,
3, 6 and 7. Eight pairs rather than four halve the per-ratio sampling noise
measured on Windows (4–7 % coefficient of variation with four pairs) without
changing any budget. Before the first timed row every generated forest and
large-subset file SHALL be flushed to stable storage, outside every timer, so the
first row does not pay for the fixture's pending write-back. After the configured multiplier, each ratio independently SHALL satisfy
the unchanged `AtLeast 0.95` budget; any one below budget fails the scenario. On
Windows the three large-file ratios SHALL be measured, validated and reported with
the same budgets but SHALL NOT fail the scenario, and the report SHALL state that
they are informational on this platform and why (the last large file's publishing
rename waits behind write-back of the just-copied data twice where the native tool
waits once — tracked as an open finding); the whole-forest ratio stays gated on
every platform.
The report SHALL honestly record the fixed order, every timed row, cache state,
native tool and mechanism, and all four gated ratios. The whole-forest
engine/native ratio `copy-tree-whole-forest-throughput-ratio` (native seconds over
engine seconds for the whole-forest copy) SHALL satisfy an `AtLeast 0.8` budget
after the configured multiplier; below it the scenario FAILs. It is measured
against the same platform-native single-threaded recursive copy the large-file
phase uses, so small-file-dominated workloads are held to a stated budget rather
than only reported.

The gated phase SHALL precede the whole-forest phase. Its mirrored subset source
and both reused destinations SHALL be removed before the whole-forest copies
begin. Disk/inode preflight SHALL project the peak concurrent
footprint of the sequential phases, not the lifetime sum of every tree created.

#### Scenario: Full profile copies a million entries
- **WHEN** `soak copy-tree --profile full` runs with sufficient disk
- **THEN** one million generated entries are copied through the operation queue, the destination entry count matches, and every deterministically sampled hash matches its source

#### Scenario: All gated ratios pass relative to native copy
- **WHEN** all eight fixed pairs complete and the primary, queue-first, and native-first large-file ratios are evaluated after the multiplier
- **THEN** the scenario passes the throughput gate only when all three ratios independently satisfy `AtLeast 0.95`

#### Scenario: Queue-first order group fails independently
- **WHEN** `copy-tree-large-file-queue-first-throughput-ratio` is below 0.95 after the multiplier while the other gated ratios satisfy their budgets
- **THEN** the scenario FAILs naming the queue-first ratio and achieved value

#### Scenario: Native-first order group fails independently
- **WHEN** `copy-tree-large-file-native-first-throughput-ratio` is below 0.95 after the multiplier while the other gated ratios satisfy their budgets
- **THEN** the scenario FAILs naming the native-first ratio and achieved value

#### Scenario: Primary aggregate fails independently
- **WHEN** `copy-tree-large-file-throughput-ratio` is below 0.95 after the multiplier while both order-group ratios satisfy their budgets
- **THEN** the scenario FAILs naming the primary ratio and achieved value

#### Scenario: Every timed row is verified without cherry-picking
- **WHEN** any of the eight timed destinations has missing or extra entries, a wrong type or size, wrong file or byte totals, or a mismatched sampled hash
- **THEN** the scenario FAILs identifying the row and mismatch without rerunning or discarding any otherwise valid row

#### Scenario: Cache controls and provenance are disclosed
- **WHEN** the gated phase runs on Unix or on a platform without the checked sync facility
- **THEN** the report records each row in fixed order, the native tool and mechanism, that page cache was not dropped, and either successful checked sync before every row or `platform_sync_unavailable`

#### Scenario: Whole-forest ratio is gated
- **WHEN** `copy-tree-whole-forest-throughput-ratio` is below 0.8 after the multiplier while all three large-file ratios satisfy their budgets
- **THEN** the scenario FAILs naming the whole-forest ratio and achieved value, and the report records it alongside the three large-file ratios

#### Scenario: Whole-forest ratio at budget passes
- **WHEN** the whole-forest ratio is at or above 0.8 after the multiplier and the large-file ratios pass
- **THEN** the throughput gate passes and the report records all four gated ratios

#### Scenario: Large-file ratios are informational on Windows
- **WHEN** the gated phase runs on Windows and a large-file ratio falls below 0.95 after the multiplier while the whole-forest ratio satisfies its budget
- **THEN** the scenario does not FAIL on that account, and the report records all four ratios, marks the large-file ones informational on this platform and names the reason

#### Scenario: Corrupt whole-forest destination fails verification
- **WHEN** a sampled whole-forest destination file's content differs from its source
- **THEN** the scenario FAILs identifying the mismatched path

#### Scenario: Large-subset scratch freed before whole-forest pair
- **WHEN** all eight gated large-file pairs have finished
- **THEN** the mirrored subset source and both reused destinations are removed before the whole-forest engine copy begins

#### Scenario: Preflight projects peak concurrent footprint
- **WHEN** copy-tree computes its disk/inode preflight requirement for a profile
- **THEN** the projected bytes and inodes equal the maximum of the gated-phase peak and whole-forest-phase peak, not the sum of all trees across both phases
