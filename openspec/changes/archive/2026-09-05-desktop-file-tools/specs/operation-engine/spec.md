## ADDED Requirements

### Requirement: Explicit file imports defer storage planning
The operation engine SHALL accept explicit-source copy/move imports without synchronously inspecting or enumerating source or destination storage. Planning SHALL run within the engine's bounded worker capacity without holding workspace, listing or queue-state locks. Preparation failures SHALL appear in the normal job outcome, and cancellation SHALL prevent later mutation after a blocked preparation resumes. The accepted request and preparation state SHALL remain distinguishable from a completed empty plan during journal recovery.

#### Scenario: Pending metadata leaves the application usable
- **WHEN** an imported source's metadata probe is blocked
- **THEN** submission has returned a job identity and queue queries and navigation can proceed before the probe is released

#### Scenario: Restart before preparation completes
- **WHEN** Helm restarts with a durable imported request whose preparation did not complete
- **THEN** recovery does not report an empty successful job or run mutations without the existing explicit recovery action

#### Scenario: Cancellation during preparation
- **WHEN** a user cancels an import while its source scan is pending
- **THEN** the worker performs no file mutation after the scan returns
