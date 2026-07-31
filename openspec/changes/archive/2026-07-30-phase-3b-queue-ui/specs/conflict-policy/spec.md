## ADDED Requirements

### Requirement: A GUI may consume Ask through query and command
A GUI submitting a job with the ask policy SHALL consume a collision by observing `AwaitingDecision`, querying the recorded conflict, and dispatching `ResolveConflict`. The engine MUST NOT invoke a GUI prompt callback or depend on the conflict card remaining open.

The GUI MAY automatically present a conflict and MAY allow that presentation to be dismissed. Dismissal MUST leave the job parked and resolvable because the durable job state, not the visible card, is authoritative.

#### Scenario: A queried conflict drives the card
- **WHEN** a GUI observes that a job is awaiting a decision and queries that job
- **THEN** the returned conflict data is sufficient to present the colliding names and supported resolutions

#### Scenario: A card decision resumes through the command surface
- **WHEN** the user chooses a conflict decision in the GUI
- **THEN** the GUI dispatches `ResolveConflict` with the job id, decision, and apply-to-all value

#### Scenario: Closing the GUI does not lose the conflict
- **WHEN** a conflict card is dismissed or the frontend exits without deciding
- **THEN** the job remains parked and a later query returns the same unresolved conflict

### Requirement: The desktop chooses Ask for file jobs
The desktop SHALL submit every copy, move, rename, make-directory, and permanent-delete job with the ask policy. It MUST NOT use an implicit overwrite, skip, rename, or fail default for GUI-submitted work.

#### Scenario: A desktop copy never silently overwrites
- **WHEN** a desktop copy meets an existing destination before the user has chosen a resolution
- **THEN** the destination remains unchanged and the job parks in `AwaitingDecision`

#### Scenario: An apply-to-all choice remains job-scoped
- **WHEN** the desktop resolves one job with Overwrite and apply-to-all
- **THEN** later conflicts in that job inherit Overwrite and a separate desktop job still parks under Ask
