## ADDED Requirements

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
