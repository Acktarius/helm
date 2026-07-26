# fake-vfs-harness Specification

## Purpose
TBD - created by archiving change phase-0-bedrock. Update Purpose after archive.
## Requirements
### Requirement: FakeVfs from builder and TOML
`helm-testkit` SHALL provide `FakeVfs` constructible via a declarative builder and a TOML fixture loader, implementing at least `list`, `metadata`, and `capabilities`, with entry names stored as `VfsName`s so fixtures can include non-UTF-8 names (builder API) on every host OS.

#### Scenario: Fixture lists children
- **WHEN** a TOML fixture defines a directory with named children
- **THEN** `FakeVfs::list` on that path returns those children

#### Scenario: Non-UTF-8 fixture name cross-platform
- **WHEN** a builder fixture adds an entry with a non-UTF-8 `VfsName`
- **THEN** `list` yields it with exact round-trip on any host OS

### Requirement: One fault-injection hook
`FakeVfs` SHALL support injecting a typed error on `list` for a given path.

#### Scenario: Injected list error
- **WHEN** a test injects `Fault::Error` on a path and calls `list`
- **THEN** the result is a typed error and MUST NOT panic

### Requirement: Scripted watch streams
`FakeVfs` SHALL implement `watch` returning a scripted `WatchStream` — tests enqueue `Created`/`Modified`/`Deleted`/`Rescan` events (including bursts and drops) so engine debounce and patching are testable without `notify` or a real filesystem, under a deterministic stepped clock.

#### Scenario: Scripted burst drives debounce test
- **WHEN** a test scripts many events into a `FakeVfs` watch and steps the deterministic clock past the debounce window
- **THEN** the engine applies one coalesced patch batch

### Requirement: Hostile-filename fixture library
`helm-testkit` SHALL ship a hostile-filename fixture set — unicode normalization pairs, emoji, newlines, trailing dots/spaces, reserved Windows names, case-collision pairs, non-UTF-8 bytes — each entry flagged with per-OS applicability, usable against both `FakeVfs` and real temp directories.

#### Scenario: Fixture applicability respected
- **WHEN** the hostile suite runs on an OS where a fixture name cannot exist
- **THEN** that fixture is skipped as inapplicable rather than failing

