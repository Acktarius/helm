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

