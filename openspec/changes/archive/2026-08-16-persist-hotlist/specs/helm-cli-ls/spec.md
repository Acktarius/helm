## ADDED Requirements

### Requirement: The CLI proves hotlist persistence across processes
`helm-cli workspace` SHALL accept `--hotlist-store PATH`, default it to `data_dir()/hotlist.toml`, attach it only to the interactive workspace session, and add `query hotlist` to the script grammar. The query SHALL print each entry's exact name and path from `Query::Hotlist` in deterministic stored order. Store load and save failures MUST make the process exit non-zero with the typed actionable error.

#### Scenario: Two processes share only the hotlist
- **WHEN** one CLI workspace process adds its current directory and exits, then a second process starts on a different directory with the same hotlist store but a different session store
- **THEN** `query hotlist` returns the first directory and `hotlist.go` navigates to it, proving session restore did not provide the entry

#### Scenario: Query hotlist is bounded and deterministic
- **WHEN** a workspace script runs `query hotlist` against multiple stored entries
- **THEN** it prints one exact name/path row per entry in persisted order and no listing rows

#### Scenario: Unrelated one-shot commands do not read hotlist state
- **WHEN** a CLI command that cannot dispatch or query hotlist opens a short-lived workspace
- **THEN** it does not resolve or load the ambient hotlist store
