## ADDED Requirements

### Requirement: Menu theme choices share truthful settings state
The toolbar theme picker SHALL use the same typed settings reads and writes as
Appearance, preserving IDs `light`, `night-helm`, `system`, `dark` and the stored
default. On every open it SHALL read the current value; loading SHALL show no
guessed selection, and read failure SHALL expose Retry. Open Settings, Keyboard
Help and More appearance settings SHALL remain available during theme loading
or failure. System SHALL follow device appearance while remaining the saved choice.

#### Scenario: A change from another surface is reflected
- **WHEN** Appearance or CLI changes the theme and the menu is opened
- **THEN** its selected choice matches the actual stored value

#### Scenario: Initial read has no guessed default
- **WHEN** the theme read is pending or fails
- **THEN** the menu shows Loading theme or a read error with Retry and no asserted selected value

#### Scenario: System changes with the device
- **WHEN** System is saved and device appearance changes
- **THEN** the rendered theme follows the device and System remains selected

### Requirement: Theme save states retain the acknowledged choice
Theme writes SHALL be serialized through the shared settings path. During a
write the menu SHALL disable further theme commits, retain the acknowledged
selection and applied theme, and identify the attempted choice as Pending with
Saving status. Success SHALL apply and select the acknowledged result without
restart and persist across restart. Failure SHALL keep the previous value and
show an inline error plus Retry for the attempted theme. Dismissing the popover
SHALL NOT cancel a dispatched write or lose a late failure; the existing global
settings-error surface SHALL own failures after dismissal. Stale reads SHALL
NOT overwrite newer acknowledged state.

#### Scenario: Successful theme change survives restart
- **WHEN** a theme write succeeds and Helm restarts
- **THEN** both the workspace and reopened menu reflect that persisted theme

#### Scenario: Pending theme does not masquerade as saved
- **WHEN** Daylight is saved and a Night Helm write is still pending
- **THEN** Daylight stays applied and checked while Night Helm is marked Pending

#### Scenario: Refused theme can be retried
- **WHEN** the settings store rejects Night Helm and the user chooses Retry
- **THEN** the previous theme remains applied until the repeated Night Helm write succeeds

#### Scenario: Late failure remains visible
- **WHEN** the popover closes before a pending write fails
- **THEN** the shell reports that failure through existing settings-error handling without reopening the popover
