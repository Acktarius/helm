## ADDED Requirements

### Requirement: The wire carries a create-file job submission
The frontend API SHALL include a create-file job submission shape naming one target path. Submitting it MUST enqueue a create-file job through the ordinary command path and MUST be snapshot-guarded with the rest of the public schema.

#### Scenario: Create-file submission is in the schema snapshot
- **WHEN** the public API schema snapshot is generated
- **THEN** it includes the create-file submission variant

#### Scenario: SubmitJob with create-file answers a job id
- **WHEN** `Command::SubmitJob` carries a create-file submission against an attached engine
- **THEN** the result names the queued job id
