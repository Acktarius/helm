## ADDED Requirements

### Requirement: Windows paths use conventional display names

Desktop labels and embedded issue messages SHALL display extended drive and UNC paths using ordinary Windows spelling. The operation SHALL retain its original path identity.

#### Scenario: Inspect a Windows operation issue

- **WHEN** the issue contains an extended drive or UNC path
- **THEN** the user reads a drive-letter path or a double-backslash server and share path
