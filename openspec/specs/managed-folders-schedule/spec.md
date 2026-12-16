# managed-folders-schedule Specification

## Purpose
Schedule daily managed-folder maintenance and independent free-space checks for the current user. Show when either task needs repair.

## Requirements

### Requirement: Scheduling is explicit and user-level

Helm SHALL install a scheduled task only when the user runs `managed schedule install`, as the current user, using the operating system's scheduler, with overlapping runs prevented. `managed schedule print` SHALL show the task without installing it, and `remove` SHALL remove only Helm's own task.

#### Scenario: Print only

- **WHEN** the user runs `managed schedule print`
- **THEN** Helm shows the scheduler definition and installs nothing

### Requirement: Scheduled runs only report by default

A scheduled run SHALL write a report and SHALL NOT move or delete anything unless the root opts in. With `auto_quarantine`, it SHALL quarantine only folders whose lease records an end time and that pass every check. With `auto_purge`, it SHALL purge only quarantined folders older than `quarantine_days`.

#### Scenario: Default policy

- **WHEN** a scheduled run finds expired folders in a root without opt-in
- **THEN** it writes the report and changes nothing

#### Scenario: Open session

- **WHEN** `auto_quarantine` is on and an expired session has no end time
- **THEN** the session is not moved and the report says it is still open

### Requirement: Helm shows the last report at startup

Desktop and TUI SHALL show a notice from the last scheduled report with the number of folders ready to quarantine, their size, and any low-free-space warning.

#### Scenario: Low disk

- **WHEN** a root's volume is below its warning threshold in the last report
- **THEN** the startup notice shows the warning with the free space

### Requirement: Automatic options explain their consequences

Settings and `helm-cli managed config` SHALL expose the daily check and the automatic set-aside and delete options with a sentence stating what each will do. The automatic options SHALL be unavailable until a daily check is installed, and enabling one SHALL require confirmation.

#### Scenario: Enable automatic set-aside

- **WHEN** the user turns on automatic set-aside for a location
- **THEN** Helm states which folders it will move and when, and saves only after the user confirms

### Requirement: Protection runs independently of daily quarantine

With explicit enablement Helm SHALL install and verify a distinct user-level check that runs at least every five minutes while the scheduler is available, even with both UIs closed. It SHALL also evaluate protection at startup and around participating jobs. Overlapping checks SHALL coordinate per volume. The existing daily task, reports and legacy opt-ins SHALL retain their original scope.

#### Scenario: Healthy steady state
- **WHEN** a scheduled check sees ample headroom with a fresh inventory and no maintenance due
- **THEN** it records health without walking project trees or creating a temporary session

#### Scenario: Broken setup
- **WHEN** installation fails, the task disappears, its command is stale or checks stop succeeding
- **THEN** Helm identifies the affected drive and missing coverage, shows the last successful check if any and offers a reviewed repair without claiming healthy protection

#### Scenario: Independent disablement
- **WHEN** protection is turned off on a machine with an existing daily check
- **THEN** only the protection task is removed and the previous daily configuration still operates as before
