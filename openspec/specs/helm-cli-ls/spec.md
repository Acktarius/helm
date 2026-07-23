# helm-cli-ls Specification

## Purpose
TBD - created by archiving change phase-0-bedrock. Update Purpose after archive.
## Requirements
### Requirement: ls drives the real stack
`helm-cli ls` SHALL accept `--provider fake`, `--fixture <toml>`, `--offset`, and `--len`, build `FakeVfs` behind the `dev-fixtures` feature (default in Phase 0), dispatch `Query::ListWindow` through `helm-api` into `helm-core`, and print the returned rows.

#### Scenario: Fixture rows printed
- **WHEN** an operator runs `helm-cli ls --provider fake --fixture <sample.toml>`
- **THEN** stdout includes the fixture's expected entry names

### Requirement: Fake provider isolated by feature
`helm-testkit` MUST link into `helm-cli` only via the `dev-fixtures` cargo feature.

#### Scenario: Feature gate exists
- **WHEN** `helm-cli` package metadata is inspected
- **THEN** `helm-testkit` is an optional/dev-fixtures dependency, not an unconditional default-free dependency outside that feature

