## MODIFIED Requirements

### Requirement: Headless SMB assistance uses the product planner

`helm-cli` SHALL expose a preview command using the same assistance planner as
the desktop. Preview SHALL be the default. An explicit `--open` flag SHALL run
the same Open sequence as `locations.open_smb_assist` without a pane: invoke
the plan's structured mount argv with the interactive wait bound, refresh
network Locations, and report success only when a matching network Location is
listed. Opener/GVfs errors and a missing Location SHALL fail the process with
the typed reason.

#### Scenario: CLI preview is inert and stable
- **WHEN** the operator runs `helm-cli smb-assist nas.local Public`
- **THEN** stdout contains stable OS, URL, and command lines and no process is launched

#### Scenario: CLI open succeeds only when a Location appears
- **WHEN** the operator supplies `--open` for a valid plan and a matching network Location is listed after the wait
- **THEN** the command exits 0 and names that Location

#### Scenario: CLI open reports opener failure
- **WHEN** the operator supplies `--open` and the mount argv fails within the wait bound with no matching Location listed
- **THEN** the process exits non-zero with the opener reason and does not print a success line

### Requirement: Open sequence navigates a matching network Location

`locations.open_smb_assist` SHALL accept host, share, and an optional target
pane. If a network Location already correlates to that host/share, it SHALL
open that Location in the pane when provided and MUST NOT spawn a process.
Otherwise it SHALL invoke the plan's structured mount argv (Linux: `gio mount`
plus the canonical URL) with the interactive wait bound (child exit or five
minutes, then detach), refresh OS network Locations, and open a newly
correlated Location in the pane when provided. A matching Location after
invoke SHALL count as success even if the child exited non-zero. A typed
opener error with no matching Location, or a missing Location after a
successful child, SHALL leave the pane unchanged. Helm MUST NOT claim it
mounted the share.

#### Scenario: Already-mounted share opens the pane without spawning
- **WHEN** a network Location whose label or root matches the host/share is already listed and the command includes a pane
- **THEN** that Location is opened in the pane and no mount argv or URL handler is spawned

#### Scenario: Successful handoff opens the pane
- **WHEN** the mount argv is invoked and a matching network Location is listed after refresh
- **THEN** the command opens that Location in the supplied pane

#### Scenario: Child error with listed Location still succeeds
- **WHEN** the mount argv exits non-zero and a matching network Location is listed after refresh
- **THEN** the command succeeds and opens that Location when a pane is supplied

#### Scenario: Missing Location is a typed failure
- **WHEN** the mount argv reports no error and no matching network Location is listed after the wait
- **THEN** the command fails with a typed share-did-not-appear error and the pane path is unchanged

### Requirement: Startup remount uses planner argv

When auto-reconnect runs for a saved SMB connection, Helm SHALL run the same
Open sequence as interactive Open (skip spawn when listed; invoke mount argv;
matching Location wins after a failed child) with the short wait bound
(~2 seconds), no credentials, and MUST NOT open a pane. Failures SHALL be
collected in the existing secret-free auto-reconnect report.

#### Scenario: Flagged SMB records a mount argv invoke
- **WHEN** workspace open auto-reconnects a saved SMB entry with `auto_reconnect = true`
- **THEN** the mount argv is invoked for that plan URL unless a matching Location was already listed, and a matching Location, if listed after the wait, is registered as a success nickname
