# soak-scenarios Specification

## Purpose
TBD - created by archiving change phase-7-soak-release-gate. Update Purpose after archive.
## Requirements
### Requirement: Copy-tree soak proves the operation engine at scale
`soak copy-tree` SHALL generate a nested, size-distributed forest (full profile:
1,000,000 entries; smoke: 100,000), copy it through the real operation engine
(queue, pre-scan, progress — not a bypass path), and verify the copy by total entry
count plus a seeded sample of content hashes (~1/1000 entries). The throughput
budget SHALL be relative and scoped the way ARCHITECTURE §3 scopes it — to large
files: bytes/s over the forest's multi-megabyte files ≥ 95% of a baseline copy of
the same forest performed in the same run by the platform's native recursive copy,
with the baseline tool and both ratios (large-file gated, whole-forest
informational) recorded in the report. The whole-forest ratio is informational
because §3's budget never covered small-file-dominated workloads, where per-entry
queue overhead (journaling, progress) structurally dominates; gating it would gate
a number §3 never promised.

The scenario SHALL run the gated large-file copy pair before the informational
whole-forest pair. After the gated pair completes, it SHALL remove the large-subset
scratch trees (mirrored subset source and both large-only destinations) before
materializing whole-forest destinations, so those phases do not hold disk
concurrently. Disk/inode preflight projection for this scenario SHALL be the peak
concurrent footprint across those sequential phases (not the lifetime sum of every
tree the scenario ever creates).

#### Scenario: Full profile copies a million entries
- **WHEN** `soak copy-tree --profile full` runs with sufficient disk
- **THEN** one million generated entries are copied through the operation queue, the destination entry count matches, and every sampled hash matches its source

#### Scenario: Throughput gated relative to native copy
- **WHEN** the operation-engine copy achieves less than 95% of the same-run native baseline throughput over the forest's large files (after multiplier)
- **THEN** the scenario FAILs naming the achieved large-file ratio

#### Scenario: Whole-forest ratio recorded but not gated
- **WHEN** the whole-forest engine/native throughput ratio falls below the large-file budget
- **THEN** the run does not FAIL on that account and the report records the whole-forest ratio alongside the gated large-file ratio

#### Scenario: Corrupt destination fails verification
- **WHEN** a sampled destination file's content differs from its source
- **THEN** the scenario FAILs identifying the mismatched path

#### Scenario: Large-subset scratch freed before whole-forest pair
- **WHEN** the gated large-file copy pair has finished
- **THEN** the large-subset source and both large-only destinations are removed before the whole-forest engine copy begins

#### Scenario: Preflight projects peak concurrent footprint
- **WHEN** copy-tree computes its disk/inode preflight requirement for a profile
- **THEN** the projected bytes and inodes equal the maximum of the gated-phase peak and the whole-forest-phase peak, not the sum of all trees across both phases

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

