## ADDED Requirements

### Requirement: Operation recovery uses the shared queue and real job state
Operation bands, Active/History and details SHALL consume the core recovery observation. Waiting SHALL be shown only for live suspended execution; failed or attention states SHALL remain truthful. Details SHALL link to the affected location and provider attempt with the action appropriate to that provider. Stop retrying SHALL disclose its shared-job scope; ordinary Cancel SHALL remain job-scoped. No network-specific queue or frontend retry timer SHALL be introduced.

#### Scenario: Inspect an interrupted SFTP copy
- **WHEN** the user opens details for a job waiting on a provider retry
- **THEN** the existing details view shows retained progress, the actual retry stage and a location link consistent with N13

#### Scenario: Inspect an unavailable SMB location
- **WHEN** a job failed after its mount disappeared
- **THEN** the queue shows its actual outcome and location/remount action consistent with N14 semantics without a resume guarantee

#### Scenario: Stop differs from cancel
- **WHEN** a shared retry affects several jobs
- **THEN** the UI names that scope before Stop retrying while Cancel continues to target the selected job
