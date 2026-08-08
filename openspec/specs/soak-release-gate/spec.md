# soak-release-gate Specification

## Purpose
TBD - created by archiving change phase-7-soak-release-gate. Update Purpose after archive.
## Requirements
### Requirement: Nightly soak workflow is committed and dispatchable
The repository SHALL carry a soak workflow with both a nightly cron schedule and a
manual dispatch trigger, running `soak all --profile smoke --check` and uploading
the JSONL report as a build artifact. While repository CI remains disabled, the
workflow SHALL remain dispatchable and carry the same explicit re-enable convention
the main CI workflow uses, so promotion to a scheduled gate is a trigger change, not
new work.

#### Scenario: Dispatch runs the smoke suite
- **WHEN** the soak workflow is manually dispatched
- **THEN** it runs `soak all --profile smoke --check` and uploads the run's JSONL report artifact

### Requirement: Release rule consumes the soak exit code
`docs/soak.md` SHALL record the release rule: a release tag requires a green
`helm-cli soak all --profile full --check` run on reference hardware, evidenced by
its JSONL report recorded in that document's calibration section. The rule SHALL be
stated so that a future release workflow can enforce it mechanically by consuming
the same exit code.

#### Scenario: Calibration entry backs the rule
- **WHEN** the full-profile suite runs green on reference hardware
- **THEN** `docs/soak.md` gains a dated calibration entry with the report's metrics and host provenance

### Requirement: Soak documentation mirrors the benchmark record
`docs/soak.md` SHALL document each scenario's budgets and their §3/§8.2 anchors, the
multiplier discipline, the smoke/full parameter sets, and how to run the suite —
serving the same calibration-record role `docs/benchmarks.md` serves for the bench
gate.

#### Scenario: Budgets are traceable to architecture
- **WHEN** a reader checks a soak budget in `docs/soak.md`
- **THEN** the entry names the architecture budget or taxonomy row it derives from and the profile parameters it is measured under

