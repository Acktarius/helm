# helm-cli-ls Specification

## Purpose
TBD - created by archiving change phase-0-bedrock. Update Purpose after archive.
## Requirements
### Requirement: ls drives the real stack
`helm-cli ls` SHALL list real local directories by default — resolving the argument path via `VPath::from_os_path` and the `MountTable`'s local mount, dispatching `Query::ListWindow` through `helm-api` into `helm-core` — and SHALL retain `--provider fake --fixture <toml>` (behind the `dev-fixtures` feature) plus `--offset`/`--len` for windowing.

#### Scenario: Real directory listed
- **WHEN** an operator runs `helm-cli ls <temp-dir>` containing known files
- **THEN** stdout includes those entry names via the core → API path

#### Scenario: Fixture rows printed
- **WHEN** an operator runs `helm-cli ls --provider fake --fixture <sample.toml>`
- **THEN** stdout includes the fixture's expected entry names

### Requirement: Fake provider isolated by feature
`helm-testkit` MUST link into `helm-cli` only via the `dev-fixtures` cargo feature.

#### Scenario: Feature gate exists
- **WHEN** `helm-cli` package metadata is inspected
- **THEN** `helm-testkit` is an optional/dev-fixtures dependency, not an unconditional default-free dependency outside that feature

### Requirement: sort and filter subcommands
`helm-cli sort <path> --key <name|ext|size|mtime> [--desc]` and `helm-cli filter <path> <pattern>` SHALL dispatch `SetSort`/`SetFilter` followed by `ListWindow` and print the resulting rows, exercising the engine's real sort and filter views headless.

#### Scenario: Sort by size descending
- **WHEN** an operator runs `helm-cli sort <dir> --key size --desc`
- **THEN** printed files appear in non-increasing size order after directories

#### Scenario: Filter narrows output
- **WHEN** an operator runs `helm-cli filter <dir> rep` against files `report.pdf` and `notes.txt`
- **THEN** stdout includes `report.pdf` and not `notes.txt`

### Requirement: watch subcommand prints patch events
`helm-cli watch <path> [--take N]` SHALL start an enumeration session with watch enabled and print each `ListingUpdated { generation, total }` event; `--take N` SHALL exit after N events for use in tests. `--take` counts **every** printed event, including the ones the initial enumeration emits — partial enumeration results are listing updates like any other, so a watch-driven change is never the first event on stdout.

#### Scenario: Bounded watch observes a change
- **WHEN** `helm-cli watch <empty dir> --take 2` is running, its first `ListingUpdated` (the completed enumeration of the empty directory, `total=0`) has been printed, and a file is then created in `<dir>`
- **THEN** the process prints a second `ListingUpdated` with a higher generation and `total` reflecting the created file, and exits 0

### Requirement: bench subcommand enforces budgets
`helm-cli bench` SHALL run the enumerate-100k / re-sort-100k / filter-keystroke suite and print measured times; with `--check` it MUST exit non-zero if any measurement exceeds its §3 budget × `HELM_BENCH_MULTIPLIER` (default 1).

#### Scenario: Budget breach fails check
- **WHEN** `helm-cli bench --check` runs with `HELM_BENCH_MULTIPLIER` set low enough that a measurement exceeds its scaled budget
- **THEN** the process exits non-zero naming the violated budget

