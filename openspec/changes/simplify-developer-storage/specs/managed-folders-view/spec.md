## MODIFIED Requirements

### Requirement: Settings guide a first-time user

Desktop and TUI SHALL offer a single keyboard-accessible Developer Storage setup with a one-sentence purpose, suggested drive goals, watched folders, an optional home for future output and separate permission for automatic permanent cleanup. The detected tool checklist SHALL be open on first setup, show names, effects and a mixed-state All control, and start with every detected tool selected for monitoring. No destination, tool, redirect, retention, layout, hook, session or quarantine setup SHALL be required for monitoring. Automation SHALL require explicit confirmation. Review SHALL show the interval, exact scope, exclusions, routing effects and permanent categories before one explicit enable action. Back SHALL preserve the draft. Cancel SHALL leave settings untouched.

#### Scenario: Enable protection by keyboard
- **WHEN** a new user selects a drive and a projects folder and confirms monitoring using the keyboard
- **THEN** the user sees the effective schedule and permission state without creating an allocation root or being asked about hooks

#### Scenario: Quick setup
- **WHEN** a developer accepts the suggested folder and goal without enabling organization or cleanup
- **THEN** the review shows drive checks and monitoring of all detected tools within the proposed folder without a location wizard, hooks or redirects

#### Scenario: First location
- **WHEN** a user chooses the first developer home by keyboard and confirms organization
- **THEN** the saved destination and future path changes match the preview and existing files stay in place

#### Scenario: First unified root setup
- **WHEN** a new user chooses a single home for builds, caches and temporary output
- **THEN** Helm proposes defaults for selected supported tools and identifies monitoring-only tools without requiring profile, layout or retention choices
- **AND** enabling the reviewed changes applies only the authorized paths

#### Scenario: Another location of the same type
- **WHEN** a user with two existing cache locations adds another watched folder
- **THEN** Helm preserves both legacy locations and their individual retention rules without asking for another set of policies

#### Scenario: Choose tools on first use
- **WHEN** four installed tools are detected and a user unchecks one
- **THEN** the list shows three selected, All is mixed and the unchecked tool is excluded in review
- **AND** returning from review preserves the choice and enabling monitoring does not grant deletion or redirection

#### Scenario: No tools detected
- **WHEN** detection finds no installations
- **THEN** Helm offers refresh and drive monitoring without requiring a tool or showing invented results

#### Scenario: Edit a drive with several folders
- **WHEN** a user opens a drive containing four watched folders
- **THEN** all four are available for inspection, addition, removal and protection
- **AND** a reviewed goal change affects that drive without changing other goals, tools or permissions

### Requirement: Settings use plain words and shared descriptions

Desktop and TUI SHALL use shared descriptions, plain language, reset actions and Settings search by label, synonym and ID. IDs and configuration sources SHALL be available in diagnostics. Developer Storage SHALL omit Advanced, the location count, layout and retention editors, wiring cards and daily policy controls. Legacy search results SHALL lead to relevant read-only details, effects and a reviewed migration or explicit CLI guidance. Existing quarantine, restore, protections and missing-location review SHALL remain reachable.

#### Scenario: Search by plain word
- **WHEN** the user searches for “keep”
- **THEN** the results open the drive goal and provide relevant legacy retention details when configured without reopening the old wizard

#### Scenario: Value from a project file
- **WHEN** a project rule protects a path
- **THEN** the user can see the reason and the source file in details

#### Scenario: Existing configuration
- **WHEN** a user with active legacy locations and schedules opens Developer Storage
- **THEN** the page shows actual drive and folder counts, discloses legacy effects separately and preserves all settings until a reviewed change

## ADDED Requirements

### Requirement: A compact overview with one-step editing

On later visits Helm SHALL lead with current drive status, a named row per drive, comparable free and goal figures with units, monitored folder counts, the effective home, selected tool names and cleanup state. Tool names SHALL use a compact summary with a count for overflow and an accessible full count. One click or keyboard activation SHALL open the complete checklist, including excluded tools and saved unavailable choices. Drive checks, inventory, protection, redirects and recovery SHALL have distinct status. Activity SHALL expose measured results, pending work, blocked reasons and relevant remedies.

#### Scenario: Return with many tools
- **WHEN** the user reopens Settings with twelve detected tools and two exclusions
- **THEN** the overview shows selected names, any overflow and the selected count without a long form
- **AND** activating Edit tools once reveals all choices with the two exclusions intact

#### Scenario: New installation arrives during review
- **WHEN** a new tool is discovered during an edit
- **THEN** the draft and focus remain stable, the new tool is identified as monitoring only within approved scope, and it gains no unreviewed permissions

#### Scenario: Current readings with partial coverage
- **WHEN** the worker has measured both drives and inventory is still running
- **THEN** Helm presents the reading time and inventory state separately without a failed-check banner
- **AND** a real shortfall or blocked folder identifies the affected drive or path and the next useful action

### Requirement: Settings remain usable across input and display modes

The desktop SHALL use Helm's Settings theme and hierarchy, aligned drive figures, a single primary action for each step, and legible text independent of color. Desktop and TUI SHALL provide named controls, predictable keyboard order, visible focus distinct from selection, keyboard access to full paths, and focus restoration on return. Background updates SHALL NOT interrupt input. Narrow layouts SHALL reflow without inaccessible controls or horizontal page scrolling.

#### Scenario: Narrow window with long paths
- **WHEN** a user edits a long path at 200% zoom in a 1280 × 720 desktop window or uses the supported narrow terminal size
- **THEN** the full path, checklist, warnings and actions are reachable without clipping and the focused row stays visible

#### Scenario: Keyboard and background activity
- **WHEN** a keyboard user toggles a tool with Space, receives a scan update and backs out with Escape
- **THEN** the update preserves the draft and focus, Escape returns to the invoking control, and nothing is applied
