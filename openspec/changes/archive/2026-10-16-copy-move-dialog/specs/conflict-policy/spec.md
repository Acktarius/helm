## ADDED Requirements

### Requirement: A collision may be resolved with a caller-supplied name
A conflict decision MAY carry a caller-chosen destination name, and the engine SHALL use that name instead of the deterministic derived one.
The engine SHALL subject it to the same write-time collision check as any other
destination. A supplied name that is itself occupied at write time SHALL park
again under the job's policy and SHALL NOT overwrite.

A supplied name SHALL NOT be expressible as a [`ConflictPolicy`], only as a
decision. A policy describes what a job does unattended, and a typed name has no
unattended meaning.

A supplied name and apply-to-all SHALL be mutually exclusive, and the decision
type SHALL make the combination unrepresentable rather than rejecting it at
runtime. One typed name cannot answer a second, different collision.

This is the one new path in this change that reaches a write, and
`ARCHITECTURE.md` §5.4 is absolute: a name the user typed earns no exemption
from the check every other destination gets.

#### Scenario: A supplied name is used
- **WHEN** a parked collision is resolved with the supplied name `report-v2.docx`
  and nothing occupies that name
- **THEN** the item is written as `report-v2.docx` and the colliding destination
  is untouched

#### Scenario: A supplied name that also collides parks again
- **WHEN** a parked collision is resolved with a supplied name that is itself
  occupied at write time
- **THEN** the job parks again and neither destination is overwritten

#### Scenario: A supplied name cannot be applied to all
- **WHEN** a caller attempts to combine a supplied name with apply-to-all
- **THEN** the combination is not representable in the decision it dispatches

#### Scenario: A supplied name is not a policy
- **WHEN** a job is submitted unattended
- **THEN** no submitted policy can carry a caller-supplied name

### Requirement: A job may be submitted to ask about failures that are not collisions
A job SHALL be submittable with an error policy of ask. Under that policy an item
failing for a reason that is not a collision SHALL park the job awaiting a
decision, using the same parked state, query and command surface that a collision
uses.

Continue and stop remain available and unchanged. A caller that cannot answer —
a script, a headless run — SHALL keep choosing one of those, and a job submitted
with ask that nobody answers SHALL remain visibly parked rather than hang
silently.

Deciding at submit time what to do about a failure that has not happened yet
forces the caller to guess. A transient network error on a mounted share is the
case that matters: continue silently skips work a retry would have completed,
and stop abandons a transfer for one recoverable fault.

#### Scenario: A failure parks under the ask policy
- **WHEN** an item in a job submitted with the ask error policy fails for a
  reason that is not a collision
- **THEN** the job enters the awaiting-decision state and the failure is
  queryable

#### Scenario: Continue and stop are unchanged
- **WHEN** a job submitted with continue, and a job submitted with stop, each
  meet an item failure
- **THEN** the first records the failure and proceeds, and the second stops the
  job, exactly as before this change

#### Scenario: An unanswered failure stays visible
- **WHEN** a job parked on a failure is never answered
- **THEN** it remains parked and resolvable, and is not reported as complete

### Requirement: A parked failure is answered by retry, skip, skip-all or abort
A job parked on a failure SHALL be resolvable with exactly one of: retry this
item, skip this item, skip every remaining failure in this job, or abort the
job. Skip-all SHALL bind only the remainder of that job, matching the existing
apply-to-all rule for collisions.

Retry SHALL be offered only where retrying the item cannot double-apply a
partially completed effect. Where an operation kind cannot be retried safely
after its particular failure, retry SHALL NOT be offered for that item.

An operation that failed part-way may have left a partial effect — a truncated
destination, or a move whose copy landed but whose source removal did not.
Re-running such an item blindly is how a retry button destroys data, and
`OPERATIONS.md` already forbids offering a control that cannot truthfully do
what it says.

#### Scenario: Retry re-attempts the item
- **WHEN** a job parked on a recoverable failure is resolved with retry and the
  underlying cause has cleared
- **THEN** the item completes and the job continues

#### Scenario: Skip-all binds the rest of the job only
- **WHEN** a job parked on a failure is resolved with skip-all
- **THEN** the job's remaining failures are recorded without parking, and a
  second job submitted with the ask policy still parks on its own failures

#### Scenario: Abort stops the job
- **WHEN** a job parked on a failure is resolved with abort
- **THEN** the job stops, its completed items remain, and its outcome counts
  report what actually happened

#### Scenario: Retry is withheld where it is unsafe
- **WHEN** an item fails in a way that leaves a partial effect that re-running
  would double-apply
- **THEN** retry is not among the decisions offered for that item

#### Scenario: Retrying does not double-apply
- **WHEN** an item that left a partial effect is retried under a kind where
  retry is offered
- **THEN** the completed work is not applied twice and the destination reflects
  exactly one application

## MODIFIED Requirements

### Requirement: Apply-to-all binds the remainder of the job
A decision MAY be marked apply-to-all, which SHALL apply it to every subsequent
collision in that job without further parking. It SHALL NOT apply to other jobs,
and SHALL NOT apply retroactively to items already resolved. A decision carrying
a caller-supplied name SHALL NOT be markable apply-to-all.

#### Scenario: Later collisions inherit the decision
- **WHEN** a job with three collisions is resolved at the first with skip and apply-to-all
- **THEN** the remaining two are skipped without parking, and the job completes

#### Scenario: Other jobs are unaffected
- **WHEN** one job is resolved with apply-to-all and a second job is running with the ask policy
- **THEN** the second job still parks on its own collisions

#### Scenario: A supplied name is not applied to later collisions
- **WHEN** a collision is resolved with a caller-supplied name
- **THEN** the decision applies to that collision only and a later collision in
  the same job parks again

### Requirement: A GUI may consume Ask through query and command
A GUI submitting a job with the ask policy SHALL consume a collision by observing `AwaitingDecision`, querying the recorded conflict, and dispatching `ResolveConflict`. The engine MUST NOT invoke a GUI prompt callback or depend on the conflict card remaining open.

The GUI MAY automatically present a conflict and MAY allow that presentation to be dismissed. Dismissal MUST leave the job parked and resolvable because the durable job state, not the visible card, is authoritative.

The same query and command surface SHALL carry failures parked under the ask
error policy, and the queried data SHALL be sufficient to present the failure's
reason and the decisions actually available for that item.

#### Scenario: A queried conflict drives the card
- **WHEN** a GUI observes that a job is awaiting a decision and queries that job
- **THEN** the returned conflict data is sufficient to present the colliding names and supported resolutions

#### Scenario: A card decision resumes through the command surface
- **WHEN** the user chooses a conflict decision in the GUI
- **THEN** the GUI dispatches `ResolveConflict` with the job id, decision, and apply-to-all value

#### Scenario: Closing the GUI does not lose the conflict
- **WHEN** a conflict card is dismissed or the frontend exits without deciding
- **THEN** the job remains parked and a later query returns the same unresolved conflict

#### Scenario: A parked failure is queryable the same way
- **WHEN** a GUI observes a job awaiting a decision because an item failed
- **THEN** the returned data identifies the failing item, its reason, and which
  of retry, skip, skip-all and abort are available for it
