## ADDED Requirements

### Requirement: Detect installed tools without running them

Helm SHALL offer local detection and refresh for Cargo, sccache, Go, Gradle, npm, pnpm, pip, uv, Jest, Vitest and Playwright. It SHALL distinguish installed tools from old data, declared dependencies, unavailable probes and unverified hints. It SHALL report stable IDs, names, local or project evidence, effective monitoring, routing and cleanup permissions, limitations and pending actions through the same core service in desktop, TUI and CLI. Detection SHALL be bounded and read-only without executing discovered files or scanning unapproved projects.

#### Scenario: Several versions and a stale cache
- **WHEN** two installed versions of npm, a project-local Jest installation and only an old pip cache are found
- **THEN** the detected list includes one npm choice and one Jest choice with their evidence
- **AND** the cache alone does not establish a pip installation

#### Scenario: Incomplete detection
- **WHEN** an installation directory becomes unreadable during refresh
- **THEN** Helm reports incomplete detection, retains saved choices and offers a retry without changing paths or permissions

### Requirement: Monitor selected tools within approved boundaries

Helm SHALL preselect every detected tool for monitoring in setup, let users choose any subset including none and persist exclusions per machine by stable tool ID. After enablement a newly detected tool SHALL be monitored automatically only within approved folders unless excluded. Detection or monitoring alone SHALL NOT expand folder scope, change a path or grant deletion. Additional routing or permanent cleanup rights SHALL require an explicit review of affected tools, categories and locations even when automation is already on.

#### Scenario: Newly installed tool
- **WHEN** a user with automatic Cargo cleanup installs Playwright after setup
- **THEN** Playwright appears selected for monitoring within approved folders and its data remains in place
- **AND** no new redirects, deletion rights or watched folders are added

#### Scenario: Exclusion survives rediscovery
- **WHEN** the user deselects npm, saves, restarts Helm and reinstalls npm in another version
- **THEN** npm remains unchecked, tool-specific monitoring and new automatic actions for npm stop, and drive sampling continues
- **AND** existing redirects are identified with a separate option to restore them

#### Scenario: Shared output and stale approvals
- **WHEN** a candidate has ambiguous ownership or a tool is excluded between preview and execution
- **THEN** Helm withholds tool-specific automatic removal, invalidates affected plans and rechecks authorization before the next batch
- **AND** matching an output name or an authorized category for another tool cannot override the exclusion

#### Scenario: Drive checks only
- **WHEN** no tools are detected or all are deselected
- **THEN** users can still monitor approved drives and receive shortfall warnings without enabling any tool integration

### Requirement: Manage tool choices headlessly

The CLI SHALL expose detection, effective choices, exclusions, monitored folders, protection exceptions, activity and proposed changes as JSON. Settings changes SHALL support side-effect-free dry runs and reject a stale review if tool eligibility, grants, scope, paths or settings changed. Changes SHALL preserve unrelated drives and independent consent.

#### Scenario: A reviewed tool changes
- **WHEN** a CLI preview proposes a redirect and the destination is replaced before confirmation
- **THEN** confirmation fails without applying the redirect and the caller receives a reason and a fresh review action
