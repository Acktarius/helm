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

### Requirement: Command registry snapshot gate enforces the keymap contract
CI SHALL enforce a committed snapshot of the command registry covering command ids, their argument schemas, and their default key bindings. A change to any of those MUST fail CI until the snapshot is deliberately updated in the same change. This makes the Total Commander compatibility contract mechanically enforced rather than prose, and a deliberate snapshot update is the point at which a keymap deviation must be documented.

#### Scenario: Removing a command fails CI
- **WHEN** a registered command id is removed without updating the snapshot
- **THEN** the snapshot test fails

#### Scenario: Changing a default binding fails CI
- **WHEN** a default key binding is changed without updating the snapshot
- **THEN** the snapshot test fails

#### Scenario: Deliberate update passes
- **WHEN** the registry changes and the snapshot is updated in the same change
- **THEN** CI passes

### Requirement: helm-platform coverage floor applies to real code
The existing `helm-platform` coverage floor SHALL be met by the drive-enumeration code introduced in this change, rather than by an error-variant display test alone.

#### Scenario: Coverage gate holds with new platform code
- **WHEN** coverage runs after drive enumeration lands in `helm-platform`
- **THEN** the crate meets its configured coverage floor

