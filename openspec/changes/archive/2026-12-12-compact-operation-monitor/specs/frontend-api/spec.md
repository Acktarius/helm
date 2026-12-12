## ADDED Requirements

### Requirement: Live queue commands
The workspace SHALL accept MoveQueuedJob with job and target IDs, PauseAllJobs and ResumeAllJobs. RevealJobPath SHALL also support active copy and move routes.

#### Scenario: Target no longer eligible
- **WHEN** a move names a job that has started or finished
- **THEN** the command returns a refusal without ordering a different pair
