## MODIFIED Requirements

### Requirement: The wire carries a job surface
`Command` SHALL carry job submission and control — submit an operation, pause, resume, resume a recovered job, cancel, and resolve a conflict. `Command::ResumeRecovered` SHALL carry an opaque job identifier and MUST be the shared route used by frontends and `helm-cli queue recover --resume`; neither consumer may require a direct engine call. `Query` SHALL carry job inspection — the queue's jobs, one job's state, and a bounded window over one job's recorded failures. `Event` SHALL carry a job variant.

Every addition SHALL be plain serialisable data, and job identifiers SHALL be opaque, exactly as tab identifiers are (ADR-0010): a caller names a job, never holds one.

#### Scenario: A job is drivable entirely over the wire
- **WHEN** a job is submitted, paused, resumed and cancelled using only commands, with its state read only through queries
- **THEN** every step succeeds and no additional interface is required

#### Scenario: A recovered job resumes entirely over the wire
- **WHEN** a reconstructed abandoned job is resumed by a desktop or CLI consumer
- **THEN** the consumer dispatches `Command::ResumeRecovered` and requires no bridge special case or direct engine handle

#### Scenario: Job identity is opaque
- **WHEN** a job identifier is inspected on the wire
- **THEN** it is an opaque value carrying no path, pointer, or process-local meaning

## ADDED Requirements

### Requirement: The recovered-resume API addition is snapshot-guarded
The `helm-api` JSON Schema snapshot SHALL include `Command::ResumeRecovered`, and generated desktop frontend types SHALL be refreshed from that snapshot in the same change. Any unreviewed difference between the Rust API, committed schema, and generated frontend types MUST fail their existing gates.

#### Scenario: Recovered resume appears in every contract
- **WHEN** the API snapshot and generated desktop command type are inspected
- **THEN** both contain `ResumeRecovered` with the same opaque job-id payload

#### Scenario: Schema drift fails
- **WHEN** the `ResumeRecovered` payload shape changes without updating the committed snapshot
- **THEN** the schema snapshot test fails
