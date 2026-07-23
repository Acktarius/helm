# cargo-workspace Specification

## Purpose
TBD - created by archiving change phase-0-bedrock. Update Purpose after archive.
## Requirements
### Requirement: Workspace matches architecture layout
The repository SHALL be a single Cargo workspace whose members include `crates/helm-api`, `crates/helm-core`, `crates/helm-vfs`, `crates/helm-ops`, `crates/helm-platform`, `crates/helm-testkit`, `apps/helm-cli`, `apps/helm-desktop`, and `apps/helm-tui`.

#### Scenario: Workspace builds
- **WHEN** a developer runs `cargo build --workspace`
- **THEN** every workspace member compiles successfully

### Requirement: Dependency rule for helm-api
`helm-api` MUST NOT depend on any other internal Helm crate. Other crates MAY depend on `helm-api`.

#### Scenario: Metadata respects boundary
- **WHEN** workspace dependency metadata is inspected
- **THEN** `helm-api` has no path dependency on `helm-core`, `helm-vfs`, `helm-ops`, `helm-platform`, `helm-testkit`, or app crates

