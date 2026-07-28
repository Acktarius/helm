## MODIFIED Requirements

### Requirement: CLI drives every write operation headless
`helm-cli` SHALL expose subcommands that create a file with given content, create a directory, delete a path in both modes, rename a path, and read a path back — so every write-side operation is exercisable end-to-end against a real filesystem without a UI, per P2.

These subcommands SHALL reach the filesystem **through the operation engine**, not by calling `helm-vfs` directly. The direct-provider access they previously used was a documented, deliberately visible exception to the layering rule in `docs/core-guide.md`, taken because no engine existed to dispatch to; that exception SHALL be removed together with the comment that recorded it.

Their surface SHALL NOT change. The exception was scoped so that discharging it would be invisible to a user, and that is the test of whether it was scoped correctly.

Assertions SHALL check the **resulting filesystem state**, not that a command printed something: after a write, the file exists with exactly the expected bytes; after a delete, the path is gone.

#### Scenario: Write then read back through the CLI
- **WHEN** the CLI writes content to a path and then reads that path
- **THEN** the output is exactly the content written, and the file exists on disk

#### Scenario: Recursive delete removes a tree
- **WHEN** the CLI deletes a populated directory in recursive mode
- **THEN** the directory and its contents no longer exist

#### Scenario: Non-recursive delete of a populated directory is refused
- **WHEN** the CLI deletes a populated directory without recursion
- **THEN** it exits non-zero with an actionable message and the directory is intact

#### Scenario: Rename moves the entry
- **WHEN** the CLI renames a path
- **THEN** the old path no longer exists and the new path holds the original content

#### Scenario: No frontend code reaches the provider directly
- **WHEN** the CLI's source is inspected
- **THEN** no operation path imports or calls a `helm-vfs` provider method, and the layering-exception comment is gone

## ADDED Requirements

### Requirement: CLI drives the operation queue headless
`helm-cli` SHALL expose subcommands that copy and move paths as jobs, list the queue, show one job, pause, resume and cancel a job, and resolve a conflict — so the queue is fully exercisable before any queue UI exists.

Job-running subcommands SHALL be usable both as fire-and-forget submissions and as foreground runs that wait for a terminal state and exit non-zero if it is not a clean completion, so a script can depend on the outcome.

P2 makes this the phase's only driver: the desktop shell deliberately does not reach the engine until the queue UI lands in Phase 3B, so anything not drivable here is not drivable at all.

#### Scenario: A copy runs to completion in the foreground
- **WHEN** the CLI copies a populated tree and waits for the job
- **THEN** it exits zero, and the destination tree matches the source in structure and content

#### Scenario: A job with a failed item exits non-zero
- **WHEN** a foreground job completes with a recorded item failure
- **THEN** the CLI exits non-zero and reports which item failed and why

#### Scenario: The queue is inspectable
- **WHEN** jobs have been submitted and the CLI lists the queue
- **THEN** each job is shown with its state and progress

#### Scenario: Pause, resume and cancel take effect
- **WHEN** a running job is paused, then resumed, then cancelled through the CLI
- **THEN** each command is reflected in the job's reported state, and cancellation leaves no partial destination

### Requirement: The CLI chooses a conflict policy explicitly and never guesses
Every job-submitting subcommand SHALL accept a conflict policy, and SHALL default to failing on a conflict rather than overwriting, skipping, or waiting.

A non-interactive caller that defaults to *ask* parks forever; one that defaults to *skip* silently does less than it was told. Failing loudly is the only default that cannot quietly violate what the user meant.

#### Scenario: A conflict with no policy given fails the item
- **WHEN** a copy meets an existing destination and no policy was specified
- **THEN** the item is recorded as failed, the CLI exits non-zero, and the existing destination is unchanged

#### Scenario: An explicit policy is honoured
- **WHEN** a copy meeting an existing destination is run with overwrite, then with skip, then with rename
- **THEN** each behaves as named, and the exit status reflects the outcome

#### Scenario: A parked job is resolvable from the command line
- **WHEN** a job submitted with the ask policy parks on a conflict
- **THEN** the CLI can show the pending conflict and resolve it, with and without apply-to-all

### Requirement: Queue state persists between CLI invocations
The CLI SHALL accept an explicit queue location, and a queue written by one invocation SHALL be readable by the next.

There is no default user-level location yet: the frontend that first needs one is the desktop shell in Phase 3B, and choosing one here would put a platform data-directory dependency in place before its consumer exists.

#### Scenario: A queue survives the process
- **WHEN** jobs are submitted in one invocation and the queue is listed in another against the same location
- **THEN** the jobs are present with their states

#### Scenario: An interrupted job is recovered on the next run
- **WHEN** a foreground job is killed mid-copy and the CLI is run again against the same queue
- **THEN** it reports the interrupted job, resumes or rolls it back, and leaves no partial destination or leftover artefact
