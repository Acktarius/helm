## ADDED Requirements

### Requirement: The shell attaches one operation engine at open
`ShellState::open` SHALL resolve the desktop queue directory, open the durable queue, and attach exactly one operation engine to the shell's long-lived core session before accepting file or job commands. The shell SHALL reuse that attachment for the lifetime of the process rather than constructing an engine per command.

If attachment fails, the shell SHALL remain available for navigation, MUST expose the failure as an actionable status error, and MUST reject file and job commands with a typed unavailable-engine error rather than pretending they succeeded.

#### Scenario: A successful open enables job dispatch
- **WHEN** `ShellState::open` resolves and opens a writable queue directory
- **THEN** one engine is attached and a subsequent file command can submit a job through the ordinary bridge

#### Scenario: A failed attachment leaves navigation usable
- **WHEN** the queue cannot be opened during shell startup
- **THEN** the window and navigation workspace remain available, the error is visible, and file commands submit no job

### Requirement: The bridge forwards file and job commands without product policy
The shell bridge SHALL forward file and job commands to the same `helm-api` command entry point used by other commands. It MUST NOT refuse commands solely because they belong to the File category, implement conflict prompts, compute progress, or directly resume recovered work.

#### Scenario: File dispatch follows the common path
- **WHEN** a registered file command is dispatched through the bridge with an attached engine
- **THEN** the bridge forwards it to `handle_command` without a file-category special case

#### Scenario: Recovered resume has no bridge escape hatch
- **WHEN** the desktop resumes a recovered job
- **THEN** the bridge forwards `Command::ResumeRecovered` and makes no direct operation-engine call

### Requirement: The shell no longer presents itself as navigator-only
Once the queue UI and engine attachment are available, desktop status copy SHALL describe operation state or queue availability and MUST NOT claim that the application is navigator-only.

#### Scenario: Ready status reflects write capability
- **WHEN** the desktop starts with an attached engine and no active jobs
- **THEN** its status copy does not say that file operations are unavailable or deferred to a later phase
