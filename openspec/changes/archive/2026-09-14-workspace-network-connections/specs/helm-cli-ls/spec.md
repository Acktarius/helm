## ADDED Requirements

### Requirement: CLI proves saved record and attempt lifecycles
Actual CLI workspace entry points SHALL expose record IDs/create/update/forget and begin/query/cancel/open attempt flows, retaining legacy nickname commands. Fixture acceptance SHALL prove migration across processes, safe rename, no-secret storage, exact mount selection, late-completion refusal, busy disconnect and separate persistence failure after usable connection.

#### Scenario: Migrated record identity
- **WHEN** CLI migrates, renames, flushes and reopens a record
- **THEN** its ID and endpoint are unchanged, old name no longer resolves, and new name connects to the fixture marker

#### Scenario: Late mount after cancel
- **WHEN** a fake opener completes after CLI cancels its target intent
- **THEN** the mount can be queried but a newer local route and its marker remain unchanged

#### Scenario: Connect with failing save
- **WHEN** fixture connection succeeds while record storage is refused
- **THEN** CLI reports distinct outcomes and can list the remote marker without reconnecting
