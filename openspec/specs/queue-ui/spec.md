# queue-ui Specification

## Purpose
TBD - created by syncing change phase-3b-queue-ui. Update Purpose after archive.
## Requirements
### Requirement: The desktop exposes aggregate queue progress
The desktop SHALL provide an always-available progress strip derived client-side from `Query::Jobs`. The aggregate MUST be computed from current job summaries rather than from event payloads, and the frontend SHALL NOT require a new aggregate-progress query.

Active jobs SHALL contribute to the aggregate and terminal jobs SHALL NOT. When all active jobs have known byte totals, the strip SHALL aggregate bytes; otherwise it SHALL aggregate item progress and MUST represent the absence of a meaningful denominator as indeterminate rather than as zero or complete.

#### Scenario: Active byte progress is summed
- **WHEN** two active jobs report 25 of 100 bytes and 50 of 100 bytes
- **THEN** the progress strip reports 75 of 200 bytes

#### Scenario: Terminal jobs do not distort current progress
- **WHEN** one completed job and one running job are returned by `Query::Jobs`
- **THEN** the aggregate is computed from the running job only

#### Scenario: Unknown totals remain honest
- **WHEN** active job summaries do not provide a meaningful aggregate denominator
- **THEN** the strip displays indeterminate progress and does not present the queue as zero percent or complete

### Requirement: The job panel keeps every job controllable and inspectable
Activating the progress strip SHALL open an expandable job panel. The panel SHALL list each job's opaque id, operation kind, state, progress, and destination summary, and SHALL expose only controls valid for that state: pause, ordinary resume, recovered resume, and cancel.

Jobs ending `CompletedWithErrors` MUST be visibly distinct from successful completion and SHALL provide access to the bounded `JobErrors` query. A parked or recovered job MUST remain reachable from the panel until the user acts on it or clears a terminal record.

#### Scenario: Running work can be paused
- **WHEN** the panel shows a running job and the user activates Pause
- **THEN** the frontend dispatches the pause command for that job and the next job query reflects the resulting state

#### Scenario: A recovered job uses the recovered transition
- **WHEN** the panel shows an abandoned recovered job and the user activates Resume
- **THEN** the frontend dispatches `ResumeRecovered` for that job rather than treating it as an ordinarily paused job

#### Scenario: Completion with errors is not reported as success
- **WHEN** a job reaches `CompletedWithErrors`
- **THEN** the panel identifies that outcome and offers the job's bounded recorded failures

### Requirement: The desktop uses a hybrid conflict card
When a job submitted under `ConflictPolicy::Ask` reaches `AwaitingDecision`, the desktop SHALL automatically open one focused conflict card showing the colliding source and destination names. The card SHALL offer Skip, Overwrite, Rename, and Fail decisions and an apply-to-all choice.

The card MAY be dismissed without deciding. Dismissal MUST NOT send a resolution or change the parked job, and the job panel SHALL remain the source of truth from which the conflict can be reopened. If multiple jobs are parked, the desktop SHALL show one card at a time and MUST indicate the remaining parked jobs in the panel.

#### Scenario: A newly parked conflict opens
- **WHEN** a queried job first enters `AwaitingDecision`
- **THEN** a focused conflict card opens with the collision and every supported decision

#### Scenario: Dismissal leaves the job parked
- **WHEN** the user dismisses a conflict card without selecting a decision
- **THEN** no `ResolveConflict` command is sent, the job remains `AwaitingDecision`, and the panel can reopen the card

#### Scenario: Apply-to-all crosses the boundary as data
- **WHEN** the user chooses Skip and enables apply-to-all
- **THEN** the frontend dispatches `ResolveConflict` naming the job, Skip, and apply-to-all

### Requirement: Name-requiring file commands prompt before dispatch
The desktop SHALL request a name before dispatching make-directory or rename. It MUST dispatch no file command and create no job when the prompt is cancelled or escaped. A confirmed non-empty name SHALL be passed as structured command arguments; copy, move, and permanent delete SHALL dispatch without a name prompt.

#### Scenario: Make directory receives its confirmed name
- **WHEN** the user invokes make-directory, enters a non-empty name, and confirms
- **THEN** the desktop dispatches the registered make-directory command with that name

#### Scenario: Rename cancellation has no side effect
- **WHEN** the user invokes rename and presses Escape
- **THEN** the prompt closes, no rename command is dispatched, and no job is created

#### Scenario: Copy does not ask for a name
- **WHEN** the user invokes copy with a valid source selection and destination pane
- **THEN** the copy command is dispatched directly without opening a name prompt

### Requirement: The desktop resolves a durable queue directory
The desktop shell SHALL open its queue under Helm's platform data directory with a `queue` child by default. When `HELM_QUEUE_DIR` is set, its value SHALL replace the complete default queue directory. The resolved path SHALL be passed to the operation engine; queue-location policy MUST NOT move into the operation engine.

If the queue directory cannot be resolved, created, read, or written, the shell SHALL still open for navigation, MUST surface an actionable error identifying the queue location or resolution failure, and MUST NOT claim that write commands are available.

#### Scenario: Platform default is used
- **WHEN** the desktop starts without `HELM_QUEUE_DIR`
- **THEN** it opens the journal in the `queue` child of Helm's platform data directory

#### Scenario: Environment override wins
- **WHEN** `HELM_QUEUE_DIR` names a writable directory at startup
- **THEN** the desktop opens that directory and does not also open the platform default

#### Scenario: An unusable queue directory does not crash the window
- **WHEN** the resolved queue directory cannot be opened
- **THEN** the navigation shell opens, an actionable queue error is visible, and no file job is accepted

### Requirement: Startup recovery shows and waits
On startup the desktop SHALL reconstruct jobs from the resolved journal and display abandoned and parked jobs in the job panel. It MUST NOT automatically resume any recovered job or resolve any recovered conflict. Filesystem work SHALL restart only after an explicit user command.

#### Scenario: An abandoned job is visible but idle
- **WHEN** the desktop opens a journal containing a job interrupted while running
- **THEN** the panel shows the recovered job and no operation item starts before explicit resume

#### Scenario: A recovered conflict remains parked
- **WHEN** the desktop opens a journal containing an awaiting-decision job
- **THEN** the job remains parked on the recorded conflict and can be resolved through the conflict card

### Requirement: Job events invalidate frontend job queries
The desktop frontend SHALL treat `JobUpdated` as invalidation. On receipt it SHALL refresh `Query::Jobs` and the affected `Query::Job`; when failures for that job are visible, it SHALL also refresh `Query::JobErrors`. It MUST NOT derive progress, conflict content, or terminal outcome solely from the event, and it SHALL NOT invalidate file listings solely because a `JobUpdated` event arrived.

#### Scenario: Progress refreshes after invalidation
- **WHEN** `JobUpdated` identifies a job whose progress changed
- **THEN** the frontend re-queries job state and renders progress from the query result

#### Scenario: A missed event is recoverable
- **WHEN** the frontend misses one or more `JobUpdated` events and later re-queries the queue
- **THEN** the strip and panel render current job state with no required state lost

#### Scenario: Job invalidation does not refresh listings
- **WHEN** `JobUpdated` arrives without a `ListingUpdated` event
- **THEN** job queries are invalidated and list-window queries are not invalidated by that event

### Requirement: Desktop file operations use Ask
Desktop-submitted copy, move, rename, make-directory, permanent-delete, and trash jobs that collide or need conflict policy SHALL use `ConflictPolicy::Ask` where the operation engine applies conflict policy. Trash items that cannot be accepted by the OS trash fail as item errors rather than conflict parks.

**Exception — create-file:** desktop-submitted create-file jobs SHALL use `ConflictPolicy::Fail`. An existing name MUST fail the item without opening the conflict card.

#### Scenario: A copy still parks under Ask
- **WHEN** the desktop submits a copy that hits an unpredicted collision
- **THEN** the job reaches `AwaitingDecision` and the hybrid conflict card can open

#### Scenario: Trash refusal is an item failure
- **WHEN** the desktop submits trash for a path the platform refuses
- **THEN** the job records a failure for that path and does not open a conflict card for it

#### Scenario: Create-file collision fails without Ask
- **WHEN** the desktop submits create-file for a name that already exists
- **THEN** the job records a failure for that path and does not open the conflict card

### Requirement: Desktop exposes undo in the global activity row
The desktop SHALL place one quiet counter-clockwise-arrow undo button at the
right edge of the global queue activity strip, above the function-key bar and
outside both panes. It SHALL use Helm's vendored regular Phosphor icon and
existing design tokens, and SHALL dispatch `file.undo` through the shared
command route.

#### Scenario: Icon is visibly global
- **WHEN** the two-pane shell renders with or without the function-key bar
- **THEN** the undo button remains beside queue progress and is not contained by either pane

#### Scenario: Pointer activation uses the registered command
- **WHEN** a ready undo button is activated
- **THEN** the desktop dispatches `file.undo` and the resulting reverse job appears in the queue surface

### Requirement: Undo button states are honest and accessible
The button SHALL derive readiness, operation label, and disabled reason from
`Query::Undo`. It SHALL remain keyboard-focusable with `aria-disabled` when
unavailable so its hover/focus tooltip and accessible label can explain the
reason. A ready label SHALL include `Undo <operation> (Ctrl+Z)`. Activation
while unavailable MUST submit no command.

#### Scenario: No action explains disabled state
- **WHEN** the undo query reports Empty
- **THEN** the focusable button is aria-disabled, explains that there is nothing to undo, and dispatches nothing

#### Scenario: Ready copy names shortcut
- **WHEN** the undo query reports a ready copy
- **THEN** the button's accessible label and tooltip contain `Undo Copy (Ctrl+Z)`

#### Scenario: Busy queue blocks activation
- **WHEN** the undo query reports Busy
- **THEN** the button explains that file work must finish and activation submits no undo command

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

