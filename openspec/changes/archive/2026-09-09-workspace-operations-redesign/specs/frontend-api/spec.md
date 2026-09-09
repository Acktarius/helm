## ADDED Requirements

### Requirement: Typed operation observation is bounded and frontend-neutral
The API SHALL add typed queue summary/window, transfer detail and file-window queries plus an addressed terminal-issue acknowledgement command. Responses SHALL carry authoritative job/order generations, totals/retained ranges and explicit unknown/unavailable/expired/not-found states. Row windows SHALL require an explicit length capped at 128, reject oversize requests with typed errors and support zero-length count-only reads. Payloads SHALL not contain whole plans, recursive file trees or credentials. Existing Jobs, Job, JobErrors and execution-control shapes SHALL remain compatible; shared schema snapshots, generated bindings and exhaustive desktop/CLI/TUI consumers SHALL be updated together.

#### Scenario: Oversized detail query fails clearly
- **WHEN** a caller requests more than 128 outcome rows
- **THEN** the API returns a typed bound error without materializing the full job

#### Scenario: Every frontend receives the same facts
- **WHEN** desktop and the live CLI session query the same job generation
- **THEN** route, current-file counters, phase and file outcomes agree without frontend-derived product state

#### Scenario: Page generation prevents mixing reordered history
- **WHEN** a job changes terminal/active membership between page reads
- **THEN** the response exposes the changed order generation so clients can re-anchor instead of combining incompatible windows

#### Scenario: Count-only reads stay empty
- **WHEN** a caller requests a window of length zero
- **THEN** the result contains counts and generation with no row payload

#### Scenario: Missing history remains distinguishable
- **WHEN** the job exists but its file observation has expired or was never recorded
- **THEN** the result distinguishes unavailable/expired detail from an unknown job and does not imply an empty successful operation

### Requirement: New observation contracts retain invalidation semantics
JobUpdated SHALL remain identity/generation invalidation rather than transporting detail histories. Authoritative queries SHALL recover current state after missed events. Acknowledgement SHALL name the observed issue version and SHALL not erase newer issues, failures or history. New API variants and states SHALL be serialization- and snapshot-guarded; any compatibility break discovered during implementation SHALL require an explicit version narrative rather than a silent shape replacement.

#### Scenario: A missed detail event is recoverable
- **WHEN** a caller misses a current-file change and later reads transfer details
- **THEN** the returned snapshot identifies the current item and counters without event replay

#### Scenario: Snapshots cover unknown and expired values
- **WHEN** API schema and round-trip tests run
- **THEN** known, unknown, expired, unavailable and absent-job observations plus acknowledgement/version fields are covered
