## MODIFIED Requirements

### Requirement: Transfer details expose overall and current-file work
Activating the operation title/current-file summary or Details SHALL open a job-addressed dialog immediately. The dialog SHALL show source/destination and location identity, overall progress and file outcomes, optional measured speed/approximate ETA/elapsed time, and separately labelled current-file progress. For small files without a meaningful partial-byte sample, the current-file track SHALL show labelled processed-file counts instead; meaningful partial-byte samples SHALL retain the byte track. Files/Issues tabs SHALL use bounded windows with loaded/total/retained information and explicit unavailable or expired states. Paths SHALL remain readable/copyable without exposing credentials. Other operation types SHALL use their truthful phase and units.

#### Scenario: File and overall percentages differ
- **WHEN** a job is 64% complete overall and its current file is 55% transferred
- **THEN** the dialog displays two separately labelled tracks and their respective byte counts

#### Scenario: Dismissal keeps work running
- **WHEN** Close or Escape dismisses a running job's Details
- **THEN** no cancel/pause command is sent, the job continues, and focus returns to the invoking control or Queue if it vanished

#### Scenario: Completion preserves inspection
- **WHEN** the inspected job completes
- **THEN** the dialog stays open and displays its final outcome without losing its identity

#### Scenario: Expired file outcomes do not look pending
- **WHEN** a requested outcome lies outside retained observation history
- **THEN** the dialog reports expired detail, retains authoritative total counts and does not label the missing row Waiting or Copied

## ADDED Requirements

### Requirement: Transfer presentation explains small-file and skipped work
Transfer views SHALL display engine-owned job byte/file rates and approximate ETA when available. A small file with no meaningful partial-byte sample SHALL use file-count progress rather than an empty current-file byte track; meaningful partial samples SHALL retain the existing byte track. Overall processing SHALL include known skipped work without calling it transferred data. A captured direct-child transfer SHALL show its source parent.

#### Scenario: Small-file copy details
- **WHEN** a many-small-file job has qualifying job-wide samples
- **THEN** Details shows file-count progress, measured files/second and bytes/second, and available approximate ETA

#### Scenario: Skipped-only history
- **WHEN** a job finishes with skipped files and no failures
- **THEN** its terminal presentation is neutral and explicitly lists skipped counts rather than showing an error with zero failures

### Requirement: History opens with a normal bounded page
Opening History SHALL request its configured bounded first page rather than retaining a one-row summary preview. Further pages SHALL preserve existing offset and total semantics.

#### Scenario: Several recent jobs are available
- **WHEN** History opens with several terminal jobs
- **THEN** its normal first page shows them without requiring a one-row Load More sequence
