## ADDED Requirements

### Requirement: Typed session query and flush command

The API SHALL expose `Query::Session` returning the current workspace
session snapshot (v1 session-store fields: active side, per-pane tabs with
paths, cursor name, selected names, and history stacks). The API SHALL
expose `Command::SessionFlush` that writes the attached session store
immediately. Both MUST fail with a typed error when no workspace is open
or when no session store is configured. Results MUST NOT include full
directory listings. Additions MUST be snapshot-guarded and transport-neutral.

#### Scenario: Session query returns live structure

- **WHEN** a consumer queries session with a live workspace that has two
  left tabs and active side right
- **THEN** the result reports those tabs and active side

#### Scenario: Flush without a store is refused

- **WHEN** `SessionFlush` runs on a workspace with no session store attached
- **THEN** the API returns a typed refusal (not false success)

#### Scenario: Snapshot guard covers the addition

- **WHEN** the schema snapshot tests run after this change
- **THEN** `Query::Session` and `Command::SessionFlush` appear in the
  guarded snapshot
