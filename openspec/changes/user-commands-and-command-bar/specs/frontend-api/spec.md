## ADDED Requirements

### Requirement: API exposes user commands, run outcomes, and pinned toolbar settings
`helm-api` SHALL expose `Query::UserCommands`, `UserCommandDefinition`, `UserCommandSnapshot`, `UserCommandsSnapshot`, `UserCommandRunPlan`, `UserCommandRunOutcome`, `Command::SaveUserCommands`, `Command::SetPinnedCommands`, and additive `UiSettingsSnapshot.pinned_commands`, guarded by the API schema snapshot.

#### Scenario: API snapshot covers user-command and pinned-command contracts
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** the additive user-command and pinned-command shapes match the committed snapshot
