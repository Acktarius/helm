## MODIFIED Requirements

### Requirement: Settings guide a first-time user

When no managed location is configured, the Settings section SHALL explain the feature in one sentence and offer a guided flow that lets the user choose a folder, choose whether it holds all types, selected types, or one type (defaulting to a unified root holding all types), configure keep times and automatic tool wiring, and preview what Helm would report there before saving. The flow SHALL NOT clean or move anything until the user confirms an explicit scan or cleanup plan.

Desktop SHALL initially show compact locations with details on demand and a name or path filter for multiple locations. Advanced settings SHALL reveal automation, tools and protection. Settings search SHALL reveal the targeted editor directly.

#### Scenario: Quick setup

- **WHEN** a desktop user chooses a folder without customization
- **THEN** the next step previews all types in per-type subfolders with inherited keep times and saving fills unset session paths and enables the managed environment in Helm without adding tool profiles or installing shell hooks

#### Scenario: First location

- **WHEN** a user with no configuration completes the guided flow using only the keyboard
- **THEN** the location is saved, the preview matched what the report then shows, and no folder was moved

#### Scenario: First unified root setup

- **WHEN** a user with no configuration completes the guided flow with all types and automatic tool setup selected
- **THEN** the root is saved in `allocate` mode for all types, session locations and bundled tool profiles are wired automatically, and no existing folder is moved during setup

#### Scenario: Another location of the same type

- **WHEN** a user adds a location whose type already has a configured location and chooses a different retention
- **THEN** the preview and saved report use the new retention for the new location and the existing location keeps its retention
