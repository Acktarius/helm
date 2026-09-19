## ADDED Requirements

### Requirement: CLI proves remote restore and interrupted operation outcomes
The CLI SHALL drive shared restore and recovery commands through existing headless fixtures and assert domain effects. Coverage SHALL include local readiness while a remote attempt is held, deliberate disconnect, restart of unavailable destinations, remote/local collision refusal, missing or denied folder actions, stop and stale completion, and real SFTP reconnect byte outcomes. Provider-specific claims SHALL be distinguished from unsupported platform runtime proof.

#### Scenario: Restore refuses collision
- **WHEN** a saved remote descriptor points to a missing provider while a same-path local fixture contains matching basenames
- **THEN** the CLI observes an Unavailable remote route, no active local selection and a usable sibling local listing

#### Scenario: Interrupted copy recovers exactly
- **WHEN** the existing SFTP fixture drops the connection during copy and allows recovery
- **THEN** CLI observation reports one provider retry and the final destination bytes and job outcome match expectations

#### Scenario: Stop settles held retry
- **WHEN** a stepped fixture holds a provider retry and CLI stops its attempt
- **THEN** all affected waiters reach the specified typed outcomes and no later retry or duplicate write occurs
