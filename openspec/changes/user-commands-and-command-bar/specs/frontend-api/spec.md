## ADDED Requirements

### Requirement: API exposes user commands, capture output, and command-bar controls
`helm-api` SHALL expose `Query::UserCommands`, `UserCommandSnapshot`, `CommandBarResultSnapshot` (exit code + bounded stdout/stderr), and additive `UiSettingsSnapshot` fields (`command_bar_visible`, `pinned_commands`), guarded by the API schema snapshot.

#### Scenario: API snapshot covers user-command and command-bar contracts
- **WHEN** `helm-api` schema snapshot tests run
- **THEN** the additive user-command and command-bar shapes match the committed snapshot
