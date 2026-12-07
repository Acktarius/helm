## MODIFIED Requirements

### Requirement: Settings guide a first-time user

When no managed location is configured, the Settings section SHALL explain the feature in one sentence and offer a guided flow that lets the user choose a folder, choose whether it holds all types, selected types, or one type (defaulting to a unified root holding all types), configure keep times and automatic tool wiring, and preview what Helm would report there before saving. The flow SHALL NOT clean or move anything until the user confirms an explicit scan or cleanup plan.

#### Scenario: First location

- **WHEN** a user with no configuration completes the guided flow using only the keyboard
- **THEN** the location is saved, the preview matched what the report then shows, and no folder was moved

#### Scenario: First unified root setup

- **WHEN** a user with no configuration completes the guided flow using the unified-root default
- **THEN** the root is saved in `allocate` mode for all types, session locations and bundled tool profiles are wired automatically, and no existing folder is moved during setup

#### Scenario: Another location of the same type

- **WHEN** a user adds a location whose type already has a configured location and chooses a different retention
- **THEN** the preview and saved report use the new retention for the new location and the existing location keeps its retention

## ADDED Requirements

### Requirement: Quick access from Locations and Tools menus

Desktop and TUI SHALL expose active managed roots and Quarantine under a dedicated **Managed** group in the Locations menu, SHALL include a direct **Managed Folders** entry in the Tools menu (with a reclaimable-space badge when a root has reclaimable folders above its threshold), and SHALL offer an optional *Pin to Favorites* toggle in the Add Location wizard plus a bindable keymap command.

#### Scenario: Jump to a managed root from Locations

- **WHEN** the user opens the Locations menu after configuring a managed root
- **THEN** the Managed group lists the root and Quarantine, and selecting either navigates the active pane directly there

### Requirement: Guided initial Scan and Move review in the Managed Folders view

The Managed Folders view (desktop and TUI) SHALL offer a **Scan & Move** action that lets the user pick folders or drives to scan, displays discovered candidates with size, detected type, and editable action (`Move`, `Move + link`, `Watch in place`, or skip), and queues confirmed relocations through Operations with undo.

#### Scenario: User scans a projects folder and moves confirmed caches

- **WHEN** the user launches Scan & Move on a projects directory, unchecks one folder, and confirms the remaining candidates
- **THEN** only the checked folders are relocated or linked via Operations, and the unchecked folder stays untouched
