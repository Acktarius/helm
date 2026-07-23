# fake-vfs-harness Specification

## Purpose
TBD - created by archiving change phase-0-bedrock. Update Purpose after archive.
## Requirements
### Requirement: FakeVfs from builder and TOML
`helm-testkit` SHALL provide `FakeVfs` constructible via a declarative builder and a TOML fixture loader, implementing at least `list`, `metadata`, and `capabilities`.

#### Scenario: Fixture lists children
- **WHEN** a TOML fixture defines a directory with named children
- **THEN** `FakeVfs::list` on that path returns those children

### Requirement: One fault-injection hook
`FakeVfs` SHALL support injecting a typed error on `list` for a given path.

#### Scenario: Injected list error
- **WHEN** a test injects `Fault::Error` on a path and calls `list`
- **THEN** the result is a typed error and MUST NOT panic

