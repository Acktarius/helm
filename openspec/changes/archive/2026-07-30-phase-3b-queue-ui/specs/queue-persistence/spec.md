## MODIFIED Requirements

### Requirement: The queue is journaled and survives the process that created it
Job submission, plan, per-item progress, conflict state and terminal outcome SHALL be recorded to a durable journal. A new engine opened against an existing journal SHALL reconstruct the queue as it stood.

Opening an existing journal in the desktop MUST NOT automatically resume an interrupted job or resolve a parked conflict. Recovered jobs SHALL remain visible and idle until an explicit `ResumeRecovered` command, and parked jobs SHALL remain awaiting their recorded decision.

`ARCHITECTURE.md` §5.4 requires that jobs survive frontend restarts. A queue held only in memory turns every crash during a long copy into an unanswerable question about what was actually written. Automatic resume would preserve the queue but violate user control by restarting filesystem writes merely because the application opened.

#### Scenario: A queue reopens with its jobs
- **WHEN** an engine with queued, running and completed jobs is dropped and a new engine opens the same journal
- **THEN** the jobs are present with their states, plans and recorded failures

#### Scenario: A parked job is still parked after a restart
- **WHEN** a job awaiting a conflict decision is interrupted by a restart
- **THEN** the reopened queue reports it awaiting the same decision, and resolving it proceeds correctly

#### Scenario: An interrupted job does not auto-resume
- **WHEN** the desktop opens a journal containing a job interrupted while running
- **THEN** the job is reconstructed as recovered and no item executes until `ResumeRecovered` explicitly names it

#### Scenario: Explicit recovery resumes from the durable checkpoint
- **WHEN** the user dispatches `ResumeRecovered` for an interrupted job
- **THEN** execution restarts after its last completed item, with the interrupted item redone from its start
