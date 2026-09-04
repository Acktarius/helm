## MODIFIED Requirements

### Requirement: Open sequence navigates a matching network Location

`locations.open_smb_assist` SHALL accept host, share, and an optional target
pane. If a network Location already correlates to that host/share, it SHALL
open that Location in the pane when provided and MUST NOT start a mount.
Otherwise it SHALL start the platform mount for the rebuilt plan URL with
the interactive wait bound (five minutes), refresh OS network Locations, and
open a newly correlated Location in the pane when provided. On Linux
desktop, that mount SHALL use GIO `mount_enclosing_volume` with GTK
`MountOperation` so the session can show the OS credential dialog. Helm
MUST NOT read or store the SMB password. CLI Open SHALL use the planner
`gio mount` argv with inherited stdio so a terminal can prompt. A matching
Location after invoke SHALL count as success even if the mount reported
failure. A typed opener error with no matching Location, or a missing
Location after a successful mount, SHALL leave the pane unchanged. Helm
MUST NOT claim it mounted the share.

#### Scenario: Already-mounted share opens the pane without spawning
- **WHEN** a network Location whose label or root matches the host/share is already listed and the command includes a pane
- **THEN** that Location is opened in the pane and no mount argv or URL handler is spawned

#### Scenario: Already-mounted GIO or gio result is not a failure
- **WHEN** GIO or `gio mount` reports that the location is already mounted
- **THEN** Helm treats that as mount success and opens a matching network Location when listed, including a Linux GVfs `smb-share:` path

#### Scenario: Linux desktop Open shows the OS credential dialog
- **WHEN** the desktop Open command runs on Linux and a matching Location is not already listed
- **THEN** GVfs is asked to mount via GTK MountOperation (not a stdio-captured `gio` child) and a matching Location listed after the wait is opened in the supplied pane

#### Scenario: Child error with listed Location still succeeds
- **WHEN** the mount reports failure and a matching network Location is listed after refresh
- **THEN** the command succeeds and opens that Location when a pane is supplied

#### Scenario: Missing Location is a typed failure
- **WHEN** the mount reports no error and no matching network Location is listed after the wait
- **THEN** the command fails with a typed share-did-not-appear error and the pane path is unchanged

### Requirement: Headless SMB assistance uses the product planner

`helm-cli` SHALL expose a preview command using the same assistance planner as
the desktop. Preview SHALL be the default. An explicit `--open` flag SHALL run
the Open sequence without a pane using the planner mount argv and inherited
stdio (so a TTY can prompt), refresh network Locations, and report success
only when a matching network Location is listed.

#### Scenario: CLI preview is inert and stable
- **WHEN** the operator runs `helm-cli smb-assist nas.local Public`
- **THEN** stdout contains stable OS, URL, and command lines and no process is launched

#### Scenario: CLI open succeeds only when a Location appears
- **WHEN** the operator supplies `--open` for a valid plan and a matching network Location is listed after the wait
- **THEN** the command exits 0 and names that Location
