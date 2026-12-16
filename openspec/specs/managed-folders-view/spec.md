# managed-folders-view Specification

## Purpose
Let desktop and terminal users inspect managed folders, set location policies, review cleanup plans, and undo moves through shared Helm operations.

## Requirements

### Requirement: Desktop and TUI show managed folders

Desktop and TUI SHALL show managed folders grouped as reclaimable, active, blocked, worktrees and caches, with size, kind, age, retention, producer and reasons, through a bounded window over the core report.

#### Scenario: Large root

- **WHEN** a root has thousands of managed folders
- **THEN** the view loads a window of them and pages on scroll

### Requirement: Actions go through shared commands and the queue

Opening, pinning, unpinning, planning, applying and restoring SHALL be command-registry commands shared with `helm-cli`. Apply SHALL show the plan with totals and blocked reasons and SHALL require confirmation; quarantine and restore SHALL appear in Operations with undo.

#### Scenario: Open a folder

- **WHEN** the user presses Enter on a managed folder
- **THEN** the active pane navigates to that folder

#### Scenario: Apply from the view

- **WHEN** the user confirms a plan in the view
- **THEN** the quarantine jobs appear in Operations and can be undone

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

### Requirement: Settings use plain words and shared descriptions

The Settings section SHALL use the plain vocabulary from the settings UX rules and the labels and descriptions from the core description records, show technical ids only as details, show which file a value came from when it is not the user's own file, and offer reset to default for each value. Every value SHALL be findable in Settings search by label, synonym and id.

#### Scenario: Search by plain word

- **WHEN** the user searches Settings for "keep"
- **THEN** the results include the retention values of managed folders

#### Scenario: Value from a project file

- **WHEN** core reports a retention value with a project's `.helm/managed.toml` as its source
- **THEN** Settings shows that file as the source

### Requirement: Settings cannot save invalid configuration

The managed-folders Settings page SHALL validate edits with the core loader and SHALL NOT save a file the loader would reject.

#### Scenario: Overlapping root

- **WHEN** the user adds a root inside an existing root
- **THEN** the page shows the conflict with a fix and does not save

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

### Requirement: Developers can see and resolve pressure

Desktop and TUI SHALL expose Developer Storage from Tools and Settings, retain existing navigation and show paged results with drive free space, reserve, commitments, effective status, last check, last recovery, pending sizes and blocked reasons. Both SHALL surface live shortfalls, **Free space now**, **Review** and targeted repair using shared commands. Manual permanent deletion SHALL show a preview with consequences and require confirmation. Legacy quarantine actions SHALL remain distinct and undoable where supported.

#### Scenario: Protection needs attention
- **WHEN** checks have stopped and the drive is below the reserve
- **THEN** the user sees the shortfall and a repair action without opening Advanced or restarting Helm

#### Scenario: Review manual cleanup
- **WHEN** the user previews Free space now
- **THEN** eligible data is separated from protected and uncertain items, cancellation leaves files untouched and confirmed progress appears in Operations without offering undo for permanent removal
