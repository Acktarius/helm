## ADDED Requirements

### Requirement: The wire carries a trash job submission
The frontend API SHALL include a trash job submission shape naming one or more target paths. Submitting it MUST enqueue a trash job through the ordinary command path and MUST be snapshot-guarded with the rest of the public schema.

#### Scenario: Trash submission is in the schema snapshot
- **WHEN** the public API schema snapshot is generated
- **THEN** it includes the trash submission variant

#### Scenario: SubmitJob with trash answers a job id
- **WHEN** `Command::SubmitJob` carries a trash submission against an attached engine
- **THEN** the result names the queued job id
