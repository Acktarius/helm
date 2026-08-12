## ADDED Requirements

### Requirement: Keyboard Help is a registered UI entry command
The registry SHALL enumerate `ui.help_open` as a no-argument `Ui` command titled `Keyboard Help`. Executing it through the transport-neutral headless command path MUST succeed without mutating workspace state, and desktop presentation MUST remain a shell concern.

#### Scenario: Headless execution succeeds
- **WHEN** a CLI or other frontend executes `ui.help_open` with null arguments
- **THEN** core reports success and leaves workspace state unchanged

#### Scenario: Registry exposes Help metadata
- **WHEN** a frontend queries the active command registry
- **THEN** the result includes `ui.help_open`, its title, category, and every current binding
