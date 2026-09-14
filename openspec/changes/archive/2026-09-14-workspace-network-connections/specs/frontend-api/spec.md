## ADDED Requirements

### Requirement: Connection records and attempts are bounded and transport-neutral
The API SHALL add stable saved IDs and explicit create/update/forget commands, begin/observe/subscribe/cancel attempt controls, and separate connect/open/save/keychain outcomes. Pending and terminal queries SHALL expose bounds, generation and typed states, never secret values. Existing nickname-based commands SHALL remain compatible adapters. Auth submission SHALL use explicit secret-bearing command fields only; observation payloads SHALL remain redacted. Desktop, CLI and TUI exhaustive consumers and snapshots SHALL update together.

#### Scenario: Attempt result
- **WHEN** a connection succeeds but saving fails
- **THEN** all frontends can distinguish usable mount from unsaved record

#### Scenario: Oversized terminal window
- **WHEN** a caller requests 129 terminal attempts
- **THEN** a typed bound error occurs without unbounded result allocation

#### Scenario: Legacy client
- **WHEN** a CLI script connects by unique nickname
- **THEN** it resolves the current stable record and uses the same core lifecycle
