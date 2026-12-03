# managed-sessions Specification

## Purpose
Give each shell or agent session its own leased temporary folder and the environment that points tools at managed locations, and record when the session ends.

## Requirements

### Requirement: Sessions get their own folder and environment

`helm-cli managed env` SHALL create a session folder with a lease in an allocate root before returning, and SHALL print `TMP`, `TEMP`, `TMPDIR`, `HELM_SESSION_DIR` and the active profiles' variables quoted for the requested shell, or as JSON. Concurrent sessions SHALL receive distinct folders.

#### Scenario: Two agents at once

- **WHEN** two agents run `managed env` at the same time
- **THEN** each receives a different, existing session folder

#### Scenario: Path with spaces

- **WHEN** the root path contains spaces and quotes
- **THEN** the printed assignments set the exact path in every shell that can represent the value

#### Scenario: Value cannot be exported to cmd

- **WHEN** cmd output is requested and an environment value contains a double quote, percent sign or newline
- **THEN** the command refuses the value with an error naming the variable and suggesting `--shell json` or `--shell pwsh`

### Requirement: Each worktree gets its own build folder

When a repository is given and the cargo profile is active, `managed env` SHALL set `CARGO_TARGET_DIR` to a folder derived from that worktree's canonical path.

#### Scenario: Two worktrees

- **WHEN** sessions are started for two worktrees of the same repository
- **THEN** their `CARGO_TARGET_DIR` values differ and stay the same across sessions in the same worktree

### Requirement: Sessions can be closed

`helm-cli managed close` SHALL record the end time in the session's lease. A session without an end time SHALL be reported as open.

#### Scenario: Closed session

- **WHEN** a session is closed
- **THEN** the report shows it as ended with its end time
