## MODIFIED Requirements

### Requirement: Terminal program resolution
Helm SHALL resolve the external terminal using a non-empty saved `tools.terminal` executable, then `HELM_TERMINAL`, then the platform default. Windows SHALL default to `cmd.exe` in a new console. Desktop Settings SHALL allow typing or browsing for an executable and clearing it to restore automatic selection. The next external launch SHALL use the saved value. The dock shell remains independently configurable.

#### Scenario: Command Prompt on Windows
- **WHEN** a Windows user presses F9 in a local pane with no override
- **THEN** a Command Prompt opens in that folder even when Windows Terminal is absent

#### Scenario: User selects a terminal
- **WHEN** a user saves a terminal executable whose path includes spaces
- **THEN** F9 and external dock handoff select that program on the next invocation

#### Scenario: Clicking F9 follows the active pane
- **WHEN** two panes show different local folders and the user clicks a pane followed by the F9 Terminal button
- **THEN** the new terminal starts in that pane's current folder, including after switching to the other pane

#### Scenario: HELM_TERMINAL overrides the default
- **WHEN** the saved terminal is empty or absent
- **THEN** a non-empty `HELM_TERMINAL` takes precedence over the platform default

#### Scenario: Missing terminal configuration is typed
- **WHEN** neither a preference, environment override nor platform default is available
- **THEN** the command fails with a typed not-configured error naming `HELM_TERMINAL`
