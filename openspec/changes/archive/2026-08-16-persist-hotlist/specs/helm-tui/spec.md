## ADDED Requirements

### Requirement: The TUI attaches and diagnoses the hotlist store
`helm-tui` SHALL resolve `HELM_HOTLIST_FILE` or the core default hotlist path and attach the loaded store to its in-process workspace. A missing file SHALL attach as an empty store. A resolution or load failure MUST NOT prevent browsing and MUST remain available as a typed startup diagnostic. A TUI hotlist picker is outside this requirement.

#### Scenario: Seeded store reaches the in-process workspace
- **WHEN** the TUI opens with an isolated hotlist file containing a valid entry
- **THEN** a normal in-process `Query::Hotlist` returns that entry

#### Scenario: Malformed store preserves browse
- **WHEN** the TUI opens with malformed hotlist TOML
- **THEN** panes remain usable, no broken store is attached, and the startup diagnostic names the hotlist failure
