## ADDED Requirements

### Requirement: CLI exposes operation detail and window contracts headlessly
The CLI SHALL expose queue views, transfer details, bounded file outcomes and versioned issue acknowledgement through its existing headless workspace-session path. Retained inspection SHALL also be reachable through one-shot queue inspection where supported. Live pause/resume/detail work SHALL execute against the same in-process engine; a separate process reading durable state SHALL report volatile observation unavailable rather than imply cross-process live control. No daemon SHALL be introduced.

#### Scenario: Headless copy proves file-level observation
- **WHEN** a controlled copy runs through the actual CLI workspace entry point
- **THEN** queries show its current item, independent overall/file counters and bounded outcomes, and the final destination bytes match the source

#### Scenario: Cancellation remains a domain outcome
- **WHEN** the CLI pauses, resumes and cancels a controlled transfer
- **THEN** observed states follow the commands and file/temporary-artifact outcomes satisfy the existing cancellation contract without claiming rollback of previously completed files

#### Scenario: Reopened queue reports missing live samples honestly
- **WHEN** a later CLI process inspects a retained or interrupted operation
- **THEN** durable state is shown, unsupported timing/file observation is unavailable, and no operation resumes automatically

#### Scenario: File-window limit is honored at the product boundary
- **WHEN** the CLI requests a valid bounded file window and then an oversized one
- **THEN** the first returns only the requested retained rows and the second returns the same typed bound failure as the shared API
