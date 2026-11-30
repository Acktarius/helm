## ADDED Requirements

### Requirement: API exposes bounded diff and directory-sync queries and commands
`helm-api` SHALL expose additive commands (`panel.compare_dirs`, `compare.files`, `sync.start`, `sync.cancel`, `sync.set_action`, `sync.preview`, `sync.apply`), bounded queries (`Query::DiffWindow`, `Query::SyncWindow`), and progress/completion events, guarded by the API schema snapshot.

#### Scenario: API snapshot covers compare, diff, and sync contracts
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** the bounded diff and sync query/command types match the committed snapshot
