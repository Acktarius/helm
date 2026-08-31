## ADDED Requirements

### Requirement: SMB assistance is transport-neutral and bounded

The frontend API SHALL expose `Query::SmbMountAssistance { host, share }` with
a matching result containing only OS, canonical URL, and command text, plus the
registered `locations.open_smb_assist` command accepting host and share. Both
surfaces SHALL validate through the same planner, SHALL use typed errors, SHALL
contain no credentials, and SHALL be guarded by the API schema snapshot and
generated desktop types.

#### Scenario: Assistance plan survives serialization
- **WHEN** a valid assistance query crosses the wire
- **THEN** OS, URL, and command round-trip exactly with no secret-bearing field

#### Scenario: Registered command cannot open an arbitrary URL
- **WHEN** a caller dispatches `locations.open_smb_assist`
- **THEN** core accepts only host/share arguments, derives the URL itself, and opens that validated URL

#### Scenario: Schema and desktop types stay aligned
- **WHEN** API schema and generated frontend checks run
- **THEN** the query, result, assistance shape, and registered command arguments match the committed contracts

