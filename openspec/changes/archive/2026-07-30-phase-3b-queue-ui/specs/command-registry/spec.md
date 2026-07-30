## ADDED Requirements

### Requirement: Recovered-job resume has a stable registered command
The command registry SHALL contain a stable command id for resuming a recovered job. Its argument schema MUST require exactly one opaque job identifier, and dispatch SHALL route to `Command::ResumeRecovered` through the ordinary command path.

The command SHALL be enumerable for frontend discovery but MAY remain unbound by default because the job panel supplies the job-specific control.

#### Scenario: Recovered resume is enumerable
- **WHEN** the registry is enumerated
- **THEN** it includes the recovered-resume command with its title, category, and job-id argument schema

#### Scenario: Valid dispatch resumes the named recovered job
- **WHEN** the recovered-resume command is dispatched with the id of an abandoned recovered job
- **THEN** the command reaches `Command::ResumeRecovered` for that job

#### Scenario: Missing job id is rejected
- **WHEN** the recovered-resume command is dispatched without a job identifier
- **THEN** argument validation returns a typed error and no job changes state

#### Scenario: No default chord is required
- **WHEN** the recovered-resume registry entry has no key binding
- **THEN** enumeration reports it as unbound and the job panel can still invoke it by id
