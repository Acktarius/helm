## MODIFIED Requirements

### Requirement: Queue ordering and interaction preserve operation identity
Active SHALL order awaiting-decision, recovered-awaiting-resume, running, paused and queued groups, using stable submission order unless the user explicitly reorders waiting work. History SHALL use stable terminal order. Byte updates MUST NOT reorder rows. Regrouping SHALL preserve keyboard focus and scroll anchors by job ID, and a pointer gesture spanning a moved row MUST NOT activate a different job. A pending/refused command SHALL be reported beside the addressed operation.

#### Scenario: Completing a neighbor cannot retarget cancellation
- **WHEN** a row completes or changes group between pointer-down and pointer-up on another job's Cancel
- **THEN** no command is sent to a replacement job and focus remains associated with the original job or a safe surviving control

#### Scenario: Move a waiter without changing the running job
- **WHEN** a user drags a waiting job to another waiting position or presses Alt+Up or Alt+Down on its handle
- **THEN** the engine and Active window use the new order and a stale move cannot retarget another operation

### Requirement: Transfer details expose overall and current-file work
Activating the operation title/current-file summary or Details SHALL open a job-addressed dialog immediately. The dialog SHALL show source/destination and location identity, overall progress and file outcomes, optional measured speed/approximate ETA/elapsed time, and separately labelled current-file progress. For small files without a meaningful partial-byte sample, the dialog SHALL show a current name when available and labelled file outcomes in the overall summary instead of a duplicate track. Meaningful partial-byte samples SHALL retain the byte track. Files/Issues tabs SHALL use bounded windows with loaded/total/retained information and explicit unavailable or expired states. Paths SHALL remain readable/copyable without exposing credentials. Other operation types SHALL use their truthful phase and units.

#### Scenario: File and overall percentages differ
- **WHEN** a job is 64% complete overall and its current file is 55% transferred
- **THEN** the dialog displays two separately labelled tracks and their respective byte counts

#### Scenario: Dismissal keeps work running
- **WHEN** Hide or Escape dismisses a running job's Details
- **THEN** no cancel/pause command is sent, the job continues, and focus returns to the invoking control or Queue if it vanished

#### Scenario: Completion preserves inspection
- **WHEN** the inspected job completes
- **THEN** the dialog stays open and displays its final outcome without losing its identity

#### Scenario: Expired file outcomes do not look pending
- **WHEN** a requested outcome lies outside retained observation history
- **THEN** the dialog reports expired detail, retains authoritative total counts and does not label the missing row Waiting or Copied

#### Scenario: Finished jobs hide live-only controls and explain unretained file lists
- **WHEN** the user opens Details for a completed, cancelled, or failed job
- **THEN** live-only fields (Transfer speed, Remaining, empty Current file bar, and the running-operation footer note) are omitted, persisted file rows are shown with verb-matched labels (such as Deleted or Moved to Trash), and when no file rows were saved (e.g., an older pre-format-13 job) the Files tab shows a plain explanation rather than a blank table

## ADDED Requirements

### Requirement: Compact operation monitoring
Active SHALL size to its job count until manually resized. Details SHALL prioritize byte progress, time and file outcomes, and expose optional speed history, transfer limits, files and issues. Neither selected paths nor plan steps may be labelled as recursive files.

#### Scenario: Inspect a folder copy
- **WHEN** a copy has known byte and recursive file progress
- **THEN** the user can read both measures, inspect recent rates and open either route in a pane without stopping the operation

#### Scenario: Cancel or hide
- **WHEN** the user requests cancellation from the band, drawer or Details
- **THEN** confirmation targets only that job and dismissing the prompt or hiding Details does not cancel it

#### Scenario: Pause a batch
- **WHEN** the user pauses all work and later resumes all
- **THEN** current workers pause at safe boundaries, live waiters are held and neither recovered work nor an unresolved decision is resumed
