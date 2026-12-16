## ADDED Requirements

### Requirement: Session completion does not depend on exit hooks

Helm SHALL record completion for sessions it supervises when ownership and child termination are confirmed. It SHALL reconcile incomplete session records only when the original owner, start time, descendant state and inactivity can be verified. An exited launcher, a reused process ID, absent end time or age alone SHALL NOT establish completion. If supervision was lost Helm SHALL require explicit closure as before.

#### Scenario: Abandoned records
- **WHEN** a scan finds old leases with no end time and cannot establish whether children still use their folders
- **THEN** Helm leaves them open with the reason and a review action without installing an exit hook

#### Scenario: Verified completion
- **WHEN** a supervised job has exited with all its children accounted for and a previously interrupted close can be verified
- **THEN** Helm records completion once and still applies all retention and safety checks before removal

#### Scenario: Ordinary program
- **WHEN** a program uses its usual temporary directory with no Helm session
- **THEN** discovery does not create a lease or infer that the entire temporary directory belongs to that program
