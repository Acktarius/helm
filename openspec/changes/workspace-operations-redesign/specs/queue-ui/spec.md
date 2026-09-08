## REMOVED Requirements

### Requirement: The desktop exposes aggregate queue progress
**Reason**: A blended percentage obscures individual running and waiting operations; the adaptive band names the operation its progress belongs to.
**Migration**: Use the adaptive operation band and bounded authoritative queue views below. Keep backend aggregate behavior for existing consumers; no global unaddressed Pause or Cancel is introduced.

## MODIFIED Requirements

### Requirement: Reference activity strip preserves truthful job controls
The activity strip SHALL present one detailed operation row for one unfinished job, two individually actionable rows for two unfinished jobs, and a named featured operation plus state counts and Queue access for three or more. Each percentage MUST belong to its labelled operation and the compact track SHALL be labelled Overall. No blended queue percentage or unaddressed global Pause/Cancel SHALL be shown. Idle, indeterminate, errors, conflicts and recovered jobs SHALL remain visible and actionable. The existing global Undo contract SHALL remain intact.

#### Scenario: Single job can be paused
- **WHEN** one running job is shown and Pause is activated
- **THEN** the existing pause route targets that job and refreshed core state is displayed

#### Scenario: Two jobs have separate controls
- **WHEN** two jobs are unfinished
- **THEN** each has its own summary, progress and state-valid addressed controls without opening the drawer

#### Scenario: Larger queue names its featured operation
- **WHEN** three or more jobs are unfinished
- **THEN** the band shows state counts and one featured operation chosen by attention, running, paused/recovered, then queued priority, with that operation's own progress and addressed controls

#### Scenario: Idle state retains global access
- **WHEN** no unfinished jobs remain
- **THEN** the compact idle strip retains Queue/History access, an unreviewed-issue indicator when needed, and focusable availability-honest Undo

#### Scenario: Recovery is not cosmetic success
- **WHEN** a recovered or errored job exists
- **THEN** its real state and valid recovery/error actions remain reachable, with no auto-resume or false completion

### Requirement: The job panel keeps every job controllable and inspectable
Activating Queue SHALL open an expandable, resizable non-modal drawer at the top of Active, separate from newest-finished-first History. Active SHALL include all unfinished states independently of retained history pages. Rows SHALL expose operation, state, truthful destination summary, progress and Details, with the opaque ID available for inspection. Only state-valid controls SHALL appear: pause, ordinary resume, recovered resume, conflict review and cancel. Controls SHALL occupy fixed Details / Pause-Resume-Review / Cancel slots.

Jobs ending `CompletedWithErrors` MUST remain distinct from success and SHALL provide access to bounded `JobErrors`. Terminal failures/errors SHALL remain discoverable through an unreviewed-issue link without increasing the unfinished count. Parked/recovered jobs MUST remain reachable until acted on or terminal. Opening the drawer SHALL NOT focus or scroll to old history; finishing the final job SHALL NOT switch tabs automatically.

#### Scenario: Running work can be paused
- **WHEN** the panel shows a running job and the user activates Pause
- **THEN** the frontend dispatches the pause command for that job and the next job query reflects the resulting state

#### Scenario: A recovered job uses the recovered transition
- **WHEN** the panel shows an abandoned recovered job and the user activates Resume
- **THEN** the frontend dispatches `ResumeRecovered` rather than ordinary resume

#### Scenario: Completion with errors is not reported as success
- **WHEN** a job reaches `CompletedWithErrors`
- **THEN** History identifies that outcome, bounded failures remain accessible, and an attention link remains until that issue version is reviewed

#### Scenario: Current work is not buried by history
- **WHEN** 100 completed jobs precede a running and a queued job
- **THEN** opening Queue displays the unfinished jobs before any history without requiring a scroll through completed jobs

#### Scenario: Missing Pause does not move Cancel
- **WHEN** adjacent running and queued rows are displayed
- **THEN** their Details and Cancel controls align in the same columns and the queued row has an empty middle action slot

### Requirement: Job events invalidate frontend job queries
The desktop frontend SHALL treat `JobUpdated` as invalidation. It SHALL refresh authoritative queue summary/visible windows and the affected job; when Details or Issues are open it SHALL also refresh the visible detail/file/error queries. It MUST NOT derive progress, conflict content or terminal outcome solely from events or invalidate file listings solely due to a job event. Requests SHALL be coalesced; hidden detail views SHALL not keep detail subscriptions alive, and stale responses for a closed/replaced dialog SHALL be discarded.

#### Scenario: Progress refreshes after invalidation
- **WHEN** `JobUpdated` identifies a changed job
- **THEN** visible job state is re-queried and rendered from the query result

#### Scenario: A missed event is recoverable
- **WHEN** the frontend misses job events and later re-queries
- **THEN** strip, drawer and any visible details recover current authoritative state

#### Scenario: Job invalidation does not refresh listings
- **WHEN** `JobUpdated` arrives without `ListingUpdated`
- **THEN** job queries are invalidated and list-window queries are not invalidated by that event

#### Scenario: Closing Details releases its work
- **WHEN** Details closes before a file-window request returns
- **THEN** extra detail observation stops and that late response cannot reopen or overwrite another dialog

## ADDED Requirements

### Requirement: Queue ordering and interaction preserve operation identity
Active SHALL order awaiting-decision, recovered-awaiting-resume, running, paused and queued groups, using stable submission order within groups. History SHALL use stable terminal order. Byte updates MUST NOT reorder rows. Regrouping SHALL preserve keyboard focus and scroll anchors by job ID, and a pointer gesture spanning a moved row MUST NOT activate a different job. A pending/refused command SHALL be reported beside the addressed operation.

#### Scenario: Completing a neighbor cannot retarget cancellation
- **WHEN** a row completes or changes group between pointer-down and pointer-up on another job's Cancel
- **THEN** no command is sent to a replacement job and focus remains associated with the original job or a safe surviving control

### Requirement: Every unfinished operation has truthful progress
Each unfinished row SHALL have a labelled progress track: known byte or item progress, an empty Not started track for fresh queued work, or indeterminate when the total is unknown. Recovered work SHALL retain known progress. Paused/blocked work SHALL suppress live speed/ETA. Completion SHALL follow authoritative terminal state, not merely 100% transferred bytes. File outcome counts SHALL distinguish copied, skipped and failed from plan items processed.

#### Scenario: Unknown is not zero
- **WHEN** a preparing job has no known denominator
- **THEN** it shows an indeterminate track and no fabricated zero or complete percentage

#### Scenario: Bytes finish before finalization
- **WHEN** transfer bytes reach the total but publication or cleanup is still running
- **THEN** the operation displays its finalization phase and is not announced Completed

### Requirement: Transfer details expose overall and current-file work
Activating the operation title/current-file summary or Details SHALL open a job-addressed dialog immediately. The dialog SHALL show source/destination and location identity, overall progress and file outcomes, optional measured speed/approximate ETA/elapsed time, and separately labelled current-file progress. Files/Issues tabs SHALL use bounded windows with loaded/total/retained information and explicit unavailable or expired states. Paths SHALL remain readable/copyable without exposing credentials. Other operation types SHALL use their truthful phase and units.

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

### Requirement: Operation surfaces remain accessible in the supported workspace
Queue SHALL expose expanded state and keyboard access without stealing focus on ordinary progress. Details SHALL use the existing modal/focus-return pattern and coordinate with the existing conflict card. Drawer resizing SHALL support pointer and keyboard input. At 1280×800 and 1024×768, enlarged text and long paths SHALL not overlap actions or cause document-level horizontal scrolling. State SHALL use text/icons as well as color; progress SHALL have accessible labels/values, announcements SHALL be limited to meaningful state changes, and reduced motion SHALL be respected across all supported themes.

#### Scenario: Narrow two-operation view remains actionable
- **WHEN** two jobs are shown at 1024×768 with long names
- **THEN** tracks can wrap under labels while Details and valid controls remain reachable and correctly addressed

#### Scenario: Conflict review has one active modal
- **WHEN** Review is activated from the drawer or Details
- **THEN** the existing addressed conflict flow opens without competing focus traps and dismissing it does not resolve the conflict
