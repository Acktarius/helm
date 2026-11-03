## ADDED Requirements

### Requirement: ls output stays content-only
`helm-cli ls` and its `sort` and `filter` subcommands SHALL print content
entries only and SHALL NOT print the parent entry, filtering it by the wire
flag rather than by name, so script output is unchanged by the pane's
navigation row. Workspace-script window queries SHALL report the parent entry
with its flag, because they exercise the same window contract the desktop
reads.

#### Scenario: ls never prints the parent entry
- **WHEN** `helm-cli ls` lists a non-root directory
- **THEN** the output lists the directory's content entries and no `..` row

#### Scenario: A workspace window query shows it with its flag
- **WHEN** a workspace script queries a tab window over a non-root directory
- **THEN** the first returned row is the parent entry, reported with the parent-entry flag set
