## ADDED Requirements

### Requirement: Approved observation scopes inherit project protections

Developer Storage SHALL apply the same confined, protection-only project rules within explicitly approved monitored directories as inside configured managed roots. Rules SHALL NOT enroll locations, authorize maintenance, shorten retention, invoke tools or change the environment. Unreadable, malformed or escaping rules SHALL block affected cleanup with a diagnostic.

#### Scenario: Protected generated fixture
- **WHEN** a project under a monitored directory marks a generated fixture as `never_touch`
- **THEN** both manual and automatic recovery preserve the fixture and identify the contributing rule

#### Scenario: Untrusted repository
- **WHEN** project rules request permission to delete another folder or run a command
- **THEN** Helm rejects the rules and performs neither action
