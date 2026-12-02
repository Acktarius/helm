## ADDED Requirements

### Requirement: Windows can ask for consent to recycle protected items

Helm SHALL allow the Windows shell to request elevation for a Recycle Bin operation that requires it. Each selected item SHALL have its own outcome. Declining consent SHALL leave the affected item in place without an automatic retry or a suggestion to delete it permanently.

#### Scenario: Approve the shell prompt

- **WHEN** a user approves elevation to recycle a protected file on a supported volume
- **THEN** Windows moves the file into the Recycle Bin and Helm reports success for that file

#### Scenario: Decline the shell prompt

- **WHEN** a user declines elevation
- **THEN** the affected item remains in place and the job records a refusal
