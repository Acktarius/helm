## MODIFIED Requirements

### Requirement: Hotlist picker overlay

The desktop shell SHALL provide a hotlist overlay that lists persisted entries from `Query::Hotlist`, allows navigating to a chosen entry via `hotlist.go`, and offers adding the active tab's path via `hotlist.add`. When `hotlist.go` requires a name argument (including after `Ctrl+D`), the shell MUST open this picker instead of the generic name prompt. Workspace chords MUST NOT reach the workspace while the hotlist overlay owns focus. An entry added successfully MUST remain present after the native desktop process is stopped and restarted against the same hotlist store.

#### Scenario: Ctrl+D opens the hotlist picker

- **WHEN** the user completes the chord bound to `hotlist.go` without a name
- **THEN** the hotlist overlay is visible (not the generic name prompt)

#### Scenario: Add current then go

- **WHEN** the user adds the current directory from the hotlist overlay and then selects that entry
- **THEN** the active tab navigates to that path via `hotlist.go`

#### Scenario: Added entry survives desktop restart

- **WHEN** the user adds the current directory, stops the desktop, restarts it with the same hotlist store, and opens the picker
- **THEN** the entry is still listed with the same name and path and selecting it navigates the active pane there
