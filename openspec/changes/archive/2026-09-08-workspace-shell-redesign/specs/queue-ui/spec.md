## ADDED Requirements

### Requirement: Reference activity strip preserves truthful job controls
The activity strip SHALL use the approved layout while retaining Query::Jobs aggregation and the existing expandable job panel. With one active job it SHALL show that job's operation/destination and only state-valid controls addressed to its opaque ID. Multiple active jobs SHALL show aggregate progress and open the panel for individual controls; the UI MUST NOT guess a target for an unlabeled global Pause or Cancel. Idle, indeterminate, errors, conflicts and recovered jobs SHALL remain visible and actionable. The global Undo contract SHALL remain intact.

#### Scenario: Single job can be paused
- **WHEN** one running job is shown and Pause is activated
- **THEN** the existing pause route targets that job and refreshed core state is displayed.

#### Scenario: Multiple jobs do not create ambiguous controls
- **WHEN** two jobs are active
- **THEN** the strip shows aggregate progress and individual actions are available in the job panel rather than targeting an arbitrary job.

#### Scenario: Idle state retains global access
- **WHEN** no active jobs remain
- **THEN** the compact idle strip retains queue access and focusable availability-honest Undo.

#### Scenario: Recovery is not cosmetic success
- **WHEN** a recovered or errored job exists
- **THEN** its real state and valid recovery/error actions remain reachable, with no auto-resume or false completion.
