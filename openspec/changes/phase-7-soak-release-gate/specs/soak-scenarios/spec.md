# soak-scenarios Specification (delta)

## ADDED Requirements

### Requirement: Copy-tree soak proves the operation engine at scale
`soak copy-tree` SHALL generate a nested, size-distributed forest (full profile:
1,000,000 entries; smoke: 100,000), copy it through the real operation engine
(queue, pre-scan, progress — not a bypass path), and verify the copy by total entry
count plus a seeded sample of content hashes (~1/1000 entries). The throughput
budget SHALL be relative: aggregate bytes/s ≥ 95% of a baseline copy of the same
forest performed in the same run by the platform's native recursive copy, with the
baseline tool and ratio recorded in the report.

#### Scenario: Full profile copies a million entries
- **WHEN** `soak copy-tree --profile full` runs with sufficient disk
- **THEN** one million generated entries are copied through the operation queue, the destination entry count matches, and every sampled hash matches its source

#### Scenario: Throughput gated relative to native copy
- **WHEN** the operation-engine copy achieves less than 95% of the same-run native baseline throughput (after multiplier)
- **THEN** the scenario FAILs naming the achieved ratio

#### Scenario: Corrupt destination fails verification
- **WHEN** a sampled destination file's content differs from its source
- **THEN** the scenario FAILs identifying the mismatched path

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
window of the first 20% of iterations, the linear-fit growth of RSS over the
remaining iterations SHALL project less than 10% (× multiplier) increase over the
full run. Absolute RSS SHALL be reported informationally. An unavailable platform
probe SHALL yield SKIPPED, never a silent pass.

#### Scenario: Leak-shaped growth fails
- **WHEN** post-warm-up RSS growth projects at or above the bound
- **THEN** the scenario FAILs reporting the fitted slope, projected growth, and sample series summary

#### Scenario: Stable memory passes with report
- **WHEN** RSS growth stays under the bound across the run
- **THEN** the scenario PASSes and the report includes warm-up window, slope, and absolute RSS percentiles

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
