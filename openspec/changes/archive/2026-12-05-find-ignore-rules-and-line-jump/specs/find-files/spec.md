## ADDED Requirements

### Requirement: Find can skip Git-ignored entries

Find SHALL offer an explicit criterion that skips entries ignored by Git for roots inside a local Git worktree. Ignore decisions SHALL come from the installed Git so they match repository rules. Ignored directories SHALL be pruned before they are listed. Tracked files SHALL never be skipped. Coverage SHALL count entries skipped by ignore rules separately from other exclusions. The criterion SHALL be off unless the user selects it.

#### Scenario: Ignored build output is pruned

- **WHEN** Find runs with the criterion in a worktree that ignores `target/`
- **THEN** `target/` is not listed, its contents are not hits, and coverage reports it as skipped by ignore rules

#### Scenario: Negation and tracked files

- **WHEN** `*.log` is ignored, `!keep.log` re-includes one file, and a tracked file also matches an ignore pattern
- **THEN** `keep.log` and the tracked file can both be hits

#### Scenario: Git unavailable

- **WHEN** the criterion is selected but Git is disabled or not installed
- **THEN** Find refuses the criterion with a typed reason instead of searching without it

#### Scenario: Root outside a worktree

- **WHEN** a search root is not inside a Git worktree or is not local
- **THEN** that root is searched normally and coverage states that ignore rules did not apply

### Requirement: Content hits carry their line position

Each content hit SHALL record the 1-based line and column of its first match. Opening the hit in the viewer SHALL go to that line.

#### Scenario: Match across a chunk boundary

- **WHEN** the first match spans two read chunks
- **THEN** the reported line and column point at the start of the match
