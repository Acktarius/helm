## MODIFIED Requirements

### Requirement: Open sequence navigates a matching network Location

`locations.open_smb_assist` SHALL accept host, share, and an optional target
pane. If a network Location already correlates to that host/share, it SHALL
open that Location only when the captured target pane/tab/route intent remains valid and MUST NOT start a mount.
Otherwise it SHALL start the platform mount for the rebuilt plan URL with
the interactive wait bound (five minutes), refresh OS network Locations, and
open a newly correlated Location only when that captured intent remains valid. On Linux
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

#### Scenario: Successful handoff opens the pane
- **WHEN** the mount argv is invoked and a matching network Location is listed after refresh
- **THEN** the command opens that Location in the supplied pane

#### Scenario: Child error with listed Location still succeeds
- **WHEN** the mount reports failure and a matching network Location is listed after refresh
- **THEN** the command succeeds and opens that Location when a pane is supplied

#### Scenario: Missing Location is a typed failure
- **WHEN** the mount reports no error and no matching network Location is listed after the wait
- **THEN** the command fails with a typed share-did-not-appear error and the pane path is unchanged

Target capture and validation SHALL apply to direct, saved and attempt-based Open, including legacy compatibility entry points. Stop waiting SHALL abandon that subscriber's navigation; a later exact mount SHALL be listed without stealing a changed or closed tab. A successful child exit without an exact Location SHALL remain a typed failure.

## ADDED Requirements

### Requirement: Late OS mount reconciliation preserves abandoned navigation
The shared attempt coordinator SHALL reconcile exact SMB mounts after OS completion while respecting caller cancellation and captured tab generation. It SHALL never substitute another tab or infer success from an OS window closing.

#### Scenario: Abandoned system sign-in
- **WHEN** the user selects Stop waiting and the OS later returns a matching mount
- **THEN** the mount is listed but the abandoned pane intent is not executed
