## ADDED Requirements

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
