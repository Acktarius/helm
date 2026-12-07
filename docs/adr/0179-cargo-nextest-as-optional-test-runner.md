# 0179. cargo-nextest as an optional test runner beside cargo test

- **Status**: Accepted
- **Date**: 2026-12-06
- **Area**: Testing, developer tooling
- **Related**: AGENTS.md § Tests (one integration-test binary per crate), `.config/nextest.toml`,
  `.test-optimize/20261206T161838Z-all-analyze.md` (action O-009)

## Context

Each crate's integration tests are one binary (`tests/integration.rs`), so every test in it shares
one process. Process-wide state therefore leaks between tests: the favorites-import worker permits
(fixed separately by giving workspaces their own pool) timed out tests in other modules under load,
and test files serialize environment changes with static locks. `cargo test` also reports no
per-test times on stable Rust; the test-speed analysis had to run the binaries with
`RUSTC_BOOTSTRAP=1 -Z unstable-options --report-time`.

## Decision

1. `cargo test` stays the documented runner in AGENTS.md, CI and Forge evidence. Nothing requires
   nextest.
2. The repository carries `.config/nextest.toml` for anyone who runs
   `cargo nextest run`. It runs each test in its own process, at two tests at a time (the shared
   VM limit), reports tests still running after 60 s, and stops one after 10 minutes. The `ci`
   profile also writes JUnit to `target/nextest/ci/junit.xml`.
3. Static locks in tests only guard per-process state (env vars, statics, per-test temp
   directories), so they stay correct when each test is its own process.

## Consequences

- Measured on 208 helm-core integration tests at 2 threads: 43.9 s under libtest and 44.3 s under
  nextest, so process-per-test costs nothing measurable here, and helm-ops' 788 tests (including the
  crash tests that re-run the test binary as a child) pass the same way under both.
- A test that passes only because another test left process state behind passes under
  `cargo test` and fails under nextest. That is a test bug to fix, not a reason to drop nextest.
- Contributors install it themselves (`cargo install cargo-nextest --locked`, or the prebuilt
  binary from nexte.st). It is not a build dependency.
