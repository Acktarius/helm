## MODIFIED Requirements

### Requirement: Name-requiring file commands prompt before dispatch
The desktop SHALL request a name before dispatching make-directory or rename. It MUST dispatch no file command and create no job when the prompt is cancelled or escaped. A confirmed non-empty name SHALL be passed as structured command arguments. Copy and move invoked without an explicit destination SHALL use the transfer request confirmation; direct transfers with an explicit destination SHALL retain their existing submission behavior. Permanent delete SHALL dispatch without a name prompt.

#### Scenario: Make directory receives its confirmed name
- **WHEN** the user invokes make-directory, enters a non-empty name, and confirms
- **THEN** the desktop dispatches the registered make-directory command with that name

#### Scenario: Rename cancellation has no side effect
- **WHEN** the user invokes rename and presses Escape
- **THEN** the prompt closes, no rename command is dispatched, and no job is created

#### Scenario: Copy does not ask for a name
- **WHEN** the user invokes copy with a valid source selection and destination pane without supplying an explicit destination
- **THEN** the transfer request opens with an editable destination rather than a separate name prompt, and no copy job is submitted until confirmation

## ADDED Requirements

### Requirement: A collision presents both sides before the user decides
A surface presenting a collision SHALL show identifying information for the
existing destination and for the incoming source — at minimum size and, where
the provider reports it, modification time — so that overwrite, skip and rename
are an informed choice. Information the engine cannot report SHALL be shown as
unavailable rather than blank or zero.

Choosing between two files without knowing which is newer or larger is guessing.
This is the one clear advantage the modern file managers hold over the orthodox
ones, and the data is largely already recorded on the parked job.

#### Scenario: Both sides are shown
- **WHEN** a job parks on a collision and the user is presented with it
- **THEN** the existing destination's size and the incoming source's size are
  both shown

#### Scenario: An unreportable field is explicit
- **WHEN** the provider cannot report a modification time for one side
- **THEN** that field reads as unavailable and no placeholder value is displayed

### Requirement: A collision can be resolved with a typed name
A surface presenting a collision SHALL allow the user to supply a replacement
name and dispatch it as the resolution. The surface SHALL NOT offer to apply a
typed name to all remaining collisions.

Typing the name at the moment of collision is what Nautilus and Dolphin do, and
it is the natural second home for the rename the transfer request dialog offers
up front.

#### Scenario: A typed name resolves the collision
- **WHEN** the user types a replacement name and confirms it
- **THEN** the resolution is dispatched carrying that name and the job resumes

#### Scenario: Apply-to-all is not offered with a typed name
- **WHEN** the user is supplying a replacement name
- **THEN** no apply-to-all affordance is presented for it

### Requirement: A job parked on a failure is presented and answerable
The queue surfaces SHALL present a job parked on an item failure with the same
prominence as one parked on a collision — counted in the attention summary,
linked from the drawer, and answerable from the details dialog — and SHALL offer
only the decisions the engine reports as available for that item.

A failure that parks but does not surface is a job that appears stalled for no
visible reason. Offering a retry the engine will refuse is the failure mode
`OPERATIONS.md` already forbids.

#### Scenario: A parked failure raises attention
- **WHEN** a job parks on an item failure
- **THEN** it is counted in the attention summary and reachable from the drawer

#### Scenario: Only available decisions are offered
- **WHEN** a job is parked on a failure whose item cannot be safely retried
- **THEN** no retry control is presented for it

#### Scenario: Answering resumes the job
- **WHEN** the user answers a parked failure from the queue surfaces
- **THEN** the decision is dispatched for that job and the job leaves the
  awaiting-decision state

### Requirement: Parked work never blocks the workspace
Presenting a collision or a failure SHALL NOT prevent the user from working in
the panes, opening other surfaces, or letting other jobs run, and dismissing the
presentation SHALL leave the job parked and resolvable.

This is already the engine's model and the reason Helm's conflict handling is
better than a modal that freezes the window. Adding failure decisions must not
quietly introduce a blocking prompt.

#### Scenario: The workspace stays usable
- **WHEN** a job is parked and its presentation is on screen
- **THEN** the panes remain navigable and other jobs continue to run

#### Scenario: Dismissal does not decide
- **WHEN** the presentation is dismissed without a decision
- **THEN** the job remains parked and can be answered later from the queue
