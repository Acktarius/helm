## MODIFIED Requirements

### Requirement: Directory hotlist
The workspace SHALL maintain an ordered hotlist of named directory shortcuts loaded from an attached `HotlistStore`, with commands to persist the active tab's path immediately and to navigate the active tab to a hotlist entry. `Query::Hotlist` SHALL expose the loaded ordered entries. Adding an existing name SHALL replace its path without moving it. `hotlist.add` MUST report success only after the durable update succeeds; without an attached store, or when persistence fails, it MUST return a typed error and leave the live list unchanged.

#### Scenario: Navigate to a hotlist entry
- **WHEN** a persisted hotlist entry pointing at `/a/b` is activated on a tab at `/x`
- **THEN** the active tab navigates to `/a/b`

#### Scenario: Added entry survives workspace reconstruction
- **WHEN** one workspace adds its active path, is destroyed, and another workspace attaches the same hotlist store
- **THEN** a fresh hotlist query returns that entry and `hotlist.go` can navigate through it

#### Scenario: Failed persistence is not false success
- **WHEN** the attached store cannot save an added active path
- **THEN** `hotlist.add` returns a typed error and both the queried live list and previous durable list remain unchanged

#### Scenario: No store refuses mutation
- **WHEN** `hotlist.add` is dispatched without an attached hotlist store
- **THEN** it returns a typed no-store error and does not create an in-memory-only favorite
