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

### Requirement: CLI drives the workspace headless
`helm-cli` SHALL expose subcommands that open a workspace, navigate panes and tabs, and print the resulting window, so every workspace behavior in this change is exercisable end-to-end against a headless core. Assertions in the CLI test suite MUST check domain side effects — resulting paths, window contents, tab structure — not merely that output was printed.

#### Scenario: Navigate and list through the CLI
- **WHEN** the CLI navigates a pane into a subdirectory and lists its window
- **THEN** the printed rows are that subdirectory's entries

#### Scenario: Tabs are independently addressable
- **WHEN** the CLI opens a second tab at a different path and lists each tab
- **THEN** each listing reflects its own tab's directory

#### Scenario: History is drivable
- **WHEN** the CLI navigates forward twice and then back
- **THEN** the reported path is the previously visited directory

### Requirement: CLI drives selection headless
`helm-cli` SHALL expose subcommands exercising the selection model — toggling entries, pattern select and deselect, invert, and select all — and SHALL report the resulting selection so it can be asserted.

#### Scenario: Pattern selection is observable
- **WHEN** the CLI selects by the pattern `*.txt` in a directory containing text and non-text files
- **THEN** the reported selection contains exactly the `.txt` entries

#### Scenario: Selection survives a re-sort through the CLI
- **WHEN** the CLI selects entries, changes the sort key, and reports the selection
- **THEN** the same entries are still selected

### Requirement: CLI resolves chords to command ids
`helm-cli` SHALL expose a subcommand that resolves a key chord against the active keymap and prints the resulting command id, so the keymap layer and the Total Commander contract are verifiable without a UI.

#### Scenario: Chord resolves to its command
- **WHEN** the CLI resolves `Ctrl+PgUp` against the default keymap
- **THEN** it prints the parent-directory command id

#### Scenario: Unbound chord reports no binding
- **WHEN** the CLI resolves a chord with no binding
- **THEN** it reports that no command is bound rather than failing

### Requirement: CLI lists the command registry
`helm-cli` SHALL expose a subcommand listing registered commands with their current bindings, and supporting a fuzzy query, so palette behavior is verifiable headless.

#### Scenario: Registry listing includes bindings
- **WHEN** the CLI lists the command registry
- **THEN** each printed command shows its id and current binding

#### Scenario: Fuzzy query narrows the list
- **WHEN** the CLI queries the registry with a subsequence of a command title
- **THEN** that command appears in the printed results

### Requirement: CLI drives every write operation headless
`helm-cli` SHALL expose subcommands that create a file with given content, create a directory, delete a path in both modes, rename a path, and read a path back — so every write-side operation is exercisable end-to-end against a real filesystem without a UI, per P2.

Assertions SHALL check the **resulting filesystem state**, not that a command printed something: after a write, the file exists with exactly the expected bytes; after a delete, the path is gone.

#### Scenario: Write then read back through the CLI
- **WHEN** the CLI writes content to a path and then reads that path
- **THEN** the output is exactly the content written, and the file exists on disk

#### Scenario: Recursive delete removes a tree
- **WHEN** the CLI deletes a populated directory in recursive mode
- **THEN** the directory and its contents no longer exist

#### Scenario: Non-recursive delete of a populated directory is refused
- **WHEN** the CLI deletes a populated directory without recursion
- **THEN** it exits non-zero with an actionable message and the directory is intact

#### Scenario: Rename moves the entry
- **WHEN** the CLI renames a path
- **THEN** the old path no longer exists and the new path holds the original content

### Requirement: Write failures surface actionably
A failed write-side operation SHALL exit non-zero and report what failed, on which path, why, and what the user can do — the same standard the workspace commands already meet.

#### Scenario: Writing into a missing parent fails clearly
- **WHEN** the CLI writes to a path whose parent directory does not exist
- **THEN** it exits non-zero and names the missing parent

