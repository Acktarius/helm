## ADDED Requirements

### Requirement: Opening a transfer request leaves unchanged panes alone
Opening the Copy or Move request SHALL capture intent without triggering a generic workspace or pane refresh. A direct addressed transfer that submits a job SHALL retain its normal refresh behavior. Accepted jobs SHALL continue to update their panes through normal job events and watches.

#### Scenario: F5 opens a request without changing the workspace
- **WHEN** F5 or F6 opens an editable request for the current choice
- **THEN** no post-command workspace refresh competes with destination validation and the panes keep their current state

#### Scenario: An accepted job changes storage
- **WHEN** confirmation accepts a job that later publishes file changes
- **THEN** the normal job events and watches still refresh the affected panes
