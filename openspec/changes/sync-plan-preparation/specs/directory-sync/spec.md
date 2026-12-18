## ADDED Requirements

### Requirement: Show progress while preparing a synchronization plan
Helm SHALL expose proposed counts and the number of verified actions once the plan is enumerated. The desktop SHALL distinguish read-only preparation from execution, keep the requested review pending across view-only navigation, and offer approval only after successful verification.

#### Scenario: Browse while a file is being checked
- **WHEN** a user requests a preview and selects a row or changes the results filter while verification is running
- **THEN** the desktop shows progress for the whole plan and presents the completed review without requiring another preview request

#### Scenario: Stop a preview
- **WHEN** verification is cancelled before completion
- **THEN** no approval receipt is issued and the user can request another preview
