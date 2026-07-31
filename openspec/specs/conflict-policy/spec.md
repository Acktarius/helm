# conflict-policy Specification

## Purpose
TBD - created by archiving change phase-3a-ii-operation-engine. Update Purpose after archive.
## Requirements
### Requirement: A job never silently overwrites
An operation SHALL NOT replace or truncate an existing destination unless the job's conflict policy explicitly permits it or a caller has explicitly resolved that collision. There SHALL be no path through the engine that writes over existing data without one of those two authorisations.

`ARCHITECTURE.md` §5.4 states this as an absolute, and it is the single behaviour that decides whether a file manager is trustworthy. Everything else in this capability exists to make it enforceable rather than aspirational.

#### Scenario: An unauthorised collision does not write
- **WHEN** a job whose policy is to ask meets an existing destination
- **THEN** the destination's content is unchanged and the job has not written to it

#### Scenario: No code path bypasses the check
- **WHEN** the conformance and fault suites run every operation kind against existing destinations
- **THEN** every kind either refuses, parks, or acts under an explicit policy, and none writes silently

### Requirement: Pre-scan resolves what can be known up front
A job SHALL scan its sources before executing, producing a plan of items with their destinations and sizes, and SHALL identify the destination collisions visible at scan time.

The scan SHALL NOT be treated as authoritative at write time. A destination absent during the scan may exist when the item runs, so the collision check SHALL be repeated at write time.

A design that resolved conflicts only from the scan would be a time-of-check-to-time-of-use hole with a user's data on the far side of it.

#### Scenario: Collisions are known before work starts
- **WHEN** a copy is submitted whose destination directory already holds two of the source names
- **THEN** the plan identifies both collisions before any byte is written

#### Scenario: A collision appearing after the scan is still caught
- **WHEN** a destination is created by something else between the scan and the item's execution
- **THEN** the collision is detected at write time and handled by the job's policy, not overwritten

### Requirement: Every job carries a conflict policy chosen by its submitter
A job SHALL be submitted with one of: ask, overwrite, skip, rename, or fail. The engine SHALL NOT supply a default that silently does more or less than the caller asked for.

A non-interactive caller that submits *ask* will park forever, which is that caller's error and must be visible as a parked job rather than hidden as a hang.

#### Scenario: Each policy behaves as named
- **WHEN** a job meeting an existing destination is run once under each of overwrite, skip, rename and fail
- **THEN** overwrite replaces the destination, skip leaves it and records the item skipped, rename writes beside it under a new name, and fail records the item failed

#### Scenario: Ask parks rather than guessing
- **WHEN** a job whose policy is ask meets a collision
- **THEN** it enters the awaiting-decision state and remains there until a decision arrives

### Requirement: A parked job is resolved by a command, never by a callback
A job awaiting a decision SHALL be resumed by an ordinary command carrying the job identifier and the decision. The engine SHALL NOT hold a caller-supplied closure, channel, or any other process-local reference to obtain a decision.

ADR-0004 keeps a socket between core and frontend possible; a prompt callback is the most natural design here and the one that would silently foreclose it. A parked, journaled job also survives the frontend that parked it — a callback dies with its caller.

#### Scenario: Resolution arrives as data
- **WHEN** a parked job is resolved
- **THEN** the resolution is a plain serialisable command naming the job and the decision, with no process-local reference in it

#### Scenario: A parked job outlives the caller that parked it
- **WHEN** the frontend that submitted a parked job exits and a new one starts against the same queue
- **THEN** the job is still parked and still resolvable

### Requirement: Apply-to-all binds the remainder of the job
A decision MAY be marked apply-to-all, which SHALL apply it to every subsequent collision in that job without further parking. It SHALL NOT apply to other jobs, and SHALL NOT apply retroactively to items already resolved.

#### Scenario: Later collisions inherit the decision
- **WHEN** a job with three collisions is resolved at the first with skip and apply-to-all
- **THEN** the remaining two are skipped without parking, and the job completes

#### Scenario: Other jobs are unaffected
- **WHEN** one job is resolved with apply-to-all and a second job is running with the ask policy
- **THEN** the second job still parks on its own collisions

### Requirement: Rename resolution is deterministic
Resolving a collision by renaming SHALL produce a name derived from the original by a documented, reproducible rule, so that the same inputs always yield the same result.

A scripted run that produces different names on different days is not reproducible, and a user cannot predict where their file went.

#### Scenario: The same collision yields the same name
- **WHEN** the same file is copied twice into a directory already holding that name, under the rename policy
- **THEN** the first produces the documented first alternative name and the second produces the documented second, deterministically

#### Scenario: Rename does not disturb the existing entry
- **WHEN** a collision is resolved by rename
- **THEN** the pre-existing destination retains its original content and name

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

