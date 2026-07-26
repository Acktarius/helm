# ci-reliability Specification

## Purpose
TBD - created by archiving change phase-0-bedrock. Update Purpose after archive.
## Requirements
### Requirement: No-panic Clippy policy on core crates
Workspace Clippy lints SHALL deny `unwrap_used`, `expect_used`, and `panic` for `helm-core`, `helm-vfs`, and `helm-ops` (allowed under `#[cfg(test)]`).

#### Scenario: Unwrap fails clippy
- **WHEN** production code in `helm-core` contains `unwrap()`
- **THEN** `cargo clippy -p helm-core -- -D warnings` fails

### Requirement: Three-OS CI workflow authored
The repository SHALL include `.github/workflows/ci.yml` with a matrix of `ubuntu-latest`, `windows-latest`, and `macos-latest` running fmt check, clippy (`-D warnings`), tests, and coverage gating for crates with real logic.

#### Scenario: Workflow present
- **WHEN** the change is complete
- **THEN** `.github/workflows/ci.yml` exists with the three-OS matrix and the listed steps

### Requirement: Executable product loop
The change MUST provide a Forge spine row naming `helm-cli ls` as runtime owner and an `e2e.json` whose steps assert fixture row names on CLI output (would fail against a stubbed handler).

#### Scenario: forge e2e run green
- **WHEN** an operator runs `forge e2e run` after implementation
- **THEN** all e2e steps exit 0 and match their `expect` patterns

### Requirement: Benchmark budget gate in CI
CI SHALL run the listing benchmark suite (`helm-cli bench --check`) as a hard gate with the §3 budgets scaled by `HELM_BENCH_MULTIPLIER` (≈3 on shared runners); a scaled-budget violation fails the build like a failing test. Strict (multiplier 1) numbers SHALL be verified on reference hardware and the calibration recorded in `docs/benchmarks.md`.

#### Scenario: Regression fails CI
- **WHEN** a change makes 100k re-sort exceed budget × multiplier on the CI runner
- **THEN** the CI job fails naming the violated budget

#### Scenario: Calibration documented
- **WHEN** the change is complete
- **THEN** `docs/benchmarks.md` records reference-hardware results for enumerate/sort/filter and the CI multiplier in effect

### Requirement: Real-filesystem hostile matrix
CI SHALL run the hostile-filename and symlink fixture suites against real temp directories on Linux, Windows, and macOS runners.

#### Scenario: Matrix job green
- **WHEN** CI runs on all three OSes
- **THEN** the real-FS fixture tests execute (with per-OS applicability skips) and pass

### Requirement: Mutation-testing baseline
The change SHALL establish a `cargo-mutants` baseline for `helm-core` and `helm-vfs`: the run procedure documented, the baseline result (caught/missed/unviable counts) recorded, and surviving mutants triaged (test added or code removed, or an explicit documented deferral).

#### Scenario: Baseline recorded
- **WHEN** the change is complete
- **THEN** a committed document records the mutation run command, results, and triage outcome for each surviving mutant

