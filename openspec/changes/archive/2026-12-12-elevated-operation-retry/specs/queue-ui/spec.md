## MODIFIED Requirements

### Requirement: A job parked on a failure is presented and answerable
The queue surfaces SHALL present a job parked on an item failure with the same
prominence as one parked on a collision — counted in the attention summary,
linked from the drawer, and answerable from the details dialog — and SHALL offer
only the decisions the engine reports as available for that item. When the engine
reports retry with administrator rights as available, the surfaces SHALL offer it
as **Retry with administrator rights** (local key **E**); when the engine reports
it unavailable for an access-denied failure, the surfaces SHALL show the typed
reason in plain words instead of a control.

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

#### Scenario: Elevated retry is offered only when available
- **WHEN** a job is parked on an access-denied failure that the engine reports eligible
- **THEN** the failure card offers **Retry with administrator rights**, and choosing it shows Helm's confirmation of the exact action before any OS prompt

## ADDED Requirements

### Requirement: Finished jobs offer elevated retry and show elevated outcomes
A finished job's Details → Issues view SHALL offer **Retry with administrator rights** for the selected eligible failures (or all eligible failures in the job) when the engine reports any as eligible, and SHALL show each failure's linked elevated job and outcome when one exists. An elevated job SHALL appear in the queue and history as linked to its origin, SHALL show "Waiting for administrator approval" while consent is pending, and SHALL show its consent outcome and bounded per-item outcomes when it ends. These presentations SHALL use the existing bounded windows of at most 128 rows.

#### Scenario: Retry eligible failures of a finished copy
- **WHEN** a copy ended `CompletedWithErrors` with two eligible access-denied failures and the user chooses Retry with administrator rights in Details
- **THEN** the confirmation lists those two actions, and after approval the queue shows a linked elevated job with the outcome of each

#### Scenario: Waiting for approval is visible
- **WHEN** an elevated job is waiting for the OS prompt
- **THEN** the queue shows it as waiting for administrator approval and its cancel control remains available
