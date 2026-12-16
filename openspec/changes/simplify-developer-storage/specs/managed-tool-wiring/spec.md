## MODIFIED Requirements

### Requirement: Setup applies wiring

The explicit legacy command `managed config add-location --auto-configure-tools` SHALL retain its preview, repair and `--no-wiring` behavior. Developer Storage setup SHALL use a separate reviewed plan limited to authorized tool paths and SHALL NOT run blanket wiring repair.

#### Scenario: CLI setup wires tools
- **WHEN** the user explicitly runs the legacy `managed config add-location main --path P --mode allocate --kinds all --auto-configure-tools`
- **THEN** the output includes the wiring report and status afterwards shows the user environment and hooks for the legacy request

#### Scenario: New organization setup
- **WHEN** a developer approves only npm cache organization
- **THEN** only the reviewed npm mapping and necessary destination directories are applied without creating hooks or changing other tool settings

### Requirement: Tool wiring in desktop and TUI settings

Desktop and TUI SHALL replace the broad wiring card with per-tool effective paths, capabilities, conflicts and reviewed actions. Where existing wiring is detected they SHALL offer a separate legacy review with current state, targeted restoration or removal, restart guidance and refresh. Retiring a hook or redirect SHALL preserve unrelated settings and user edits.

#### Scenario: Repair from desktop
- **WHEN** a user reviews and confirms a repair for one selected cache mapping from the desktop tool list
- **THEN** Helm repairs only that mapping, refreshes the effective path and leaves unrelated tool settings and absent hooks alone

#### Scenario: Review an existing installation
- **WHEN** a machine has eight cache redirects, two old hooks and a user-edited path
- **THEN** a user can preview removing only the two hooks and retain every cache mapping
- **AND** a conflicting user edit is preserved and explained if restoration is requested

### Requirement: Disk protection works without routing

Enabling, checking, repairing or disabling Developer Storage SHALL NOT invoke wiring repair, install or remove hooks, allocate a managed temporary folder, change cache paths or write `TEMP`, `TMP`, `TMPDIR` or tool environment values. Hook status SHALL be separate from protection health. Explicit legacy wiring commands SHALL retain their opt-in behaviour. A user MAY separately approve organization during the same review.

#### Scenario: New machine
- **WHEN** a user protects a drive with no shell or agent integrations
- **THEN** scheduled discovery and approved recovery work in a profile-free environment and no new redirect appears

#### Scenario: Existing machine
- **WHEN** an upgrade detects existing shell hooks, Claude Code integration and redirected temp
- **THEN** the protection preview shows those settings without changing them or treating their presence as proof of cleanup

## ADDED Requirements

### Requirement: One optional home for future output

Helm SHALL offer one configurable local developer home, reuse compatible existing mappings and propose defaults for selected tools under `cache`, `builds` and `temp`. A reviewed plan SHALL identify each change, prior value, supported launch context and any conflict or restart need. Only supported, authorized future writes SHALL be redirected. Helm SHALL leave existing files, global temp settings, shell profiles, agent hooks and project files untouched. Tools without reliable routing SHALL show the effective limitation. Changing the home SHALL NOT silently enroll folders, migrate data, grant cleanup or discard custom paths.

#### Scenario: Reuse a home
- **WHEN** a user chooses an existing developer home with compatible cache settings
- **THEN** unchanged paths are reused, new paths require review and no previous output is moved, copied, linked or deleted

#### Scenario: A path becomes unavailable
- **WHEN** a home is missing, replaced, unwritable or conflicts with user configuration
- **THEN** affected routing is blocked with an actionable explanation and independent monitoring continues
- **AND** a failed apply restores unchanged owned writes or reports outstanding conflicts without claiming success

### Requirement: Supervised tools and agents can request isolated paths

Helm SHALL provide a shared CLI and launch contract for selected tools and agents to preview paths as JSON and run a command with approved child-only settings. Builds SHALL be isolated by worktree and temporary output by supervised session. Helm SHALL preserve command arguments, exit status, session evidence and reservation safeguards. It SHALL identify literal path overrides in supported instruction and script files within approved folders, report their source and suggest a replacement without executing or rewriting those files.

#### Scenario: Two builds and two tests
- **WHEN** authorized Cargo builds run in two worktrees and two Jest jobs run concurrently through Helm
- **THEN** build destinations differ by worktree and remain stable on reuse, both tests have distinct private temp paths under the chosen home and the parent environment is unchanged

#### Scenario: A project forces another path
- **WHEN** a supported instruction explicitly sets temp to `S:\jest-tmp` or build output to `S:\cargo-tgt`
- **THEN** Helm reports the override and a usable launch suggestion without changing that file or claiming redirection of independent commands
- **AND** it does not follow a reference outside approved folders to inspect its contents
