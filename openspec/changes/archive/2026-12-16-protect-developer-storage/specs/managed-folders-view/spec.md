## MODIFIED Requirements

### Requirement: Settings guide a first-time user

Desktop and TUI SHALL present Developer Storage first, explaining its purpose in one sentence and offering keyboard-accessible drive selection, suggested free-space targets, monitored folders, a preview and one explicit enable action. The review SHALL describe scheduled work, permanent deletion categories and the option to monitor only. No destination, routing, session or retention setup SHALL be required.

Advanced settings SHALL retain the existing guided location flow, including a folder, all types by default or selected or single types, retention, optional automatic tool setup and a report preview. Desktop SHALL show compact locations with details on demand and a name or path filter for multiple locations. Advanced settings SHALL expose legacy automation, tools and protection. Settings search SHALL reveal the targeted editor directly. Adding a location SHALL NOT move or clean files.

#### Scenario: Enable protection by keyboard

- **WHEN** a new user selects a drive and a projects folder and confirms the suggested protection using the keyboard
- **THEN** the user sees the effective schedule and permission state without creating an allocation root or being asked about hooks

#### Scenario: Quick setup

- **WHEN** a desktop user chooses a folder in Advanced without customization
- **THEN** the next step previews all types in per-type subfolders with inherited keep times and saving fills unset session paths and enables the managed environment in Helm without adding tool profiles or installing shell hooks

#### Scenario: First location

- **WHEN** a user with no configuration completes the Advanced location flow using only the keyboard
- **THEN** the location is saved, the preview matched what the report then shows, and no folder was moved

#### Scenario: First unified root setup

- **WHEN** a user with no configuration completes the Advanced flow with all types and automatic tool setup selected
- **THEN** the root is saved in `allocate` mode for all types, session locations and bundled tool profiles are wired automatically, and no existing folder is moved during setup

#### Scenario: Another location of the same type

- **WHEN** a user adds a location whose type already has a configured location and chooses a different retention
- **THEN** the preview and saved report use the new retention for the new location and the existing location keeps its retention

## ADDED Requirements

### Requirement: Developers can see and resolve pressure

Desktop and TUI SHALL expose Developer Storage from Tools and Settings, retain existing navigation and show paged results with drive free space, reserve, commitments, effective status, last check, last recovery, pending sizes and blocked reasons. Both SHALL surface live shortfalls, **Free space now**, **Review** and targeted repair using shared commands. Manual permanent deletion SHALL show a preview with consequences and require confirmation. Legacy quarantine actions SHALL remain distinct and undoable where supported.

#### Scenario: Protection needs attention
- **WHEN** checks have stopped and the drive is below the reserve
- **THEN** the user sees the shortfall and a repair action without opening Advanced or restarting Helm

#### Scenario: Review manual cleanup
- **WHEN** the user previews Free space now
- **THEN** eligible data is separated from protected and uncertain items, cancellation leaves files untouched and confirmed progress appears in Operations without offering undo for permanent removal
