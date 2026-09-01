## MODIFIED Requirements

### Requirement: SMB assistance is transport-neutral and bounded

The frontend API SHALL expose `Query::SmbMountAssistance { host, share }` with
a matching result containing only OS, canonical URL, and command text, plus the
registered `locations.open_smb_assist` command accepting host, share, and an
optional pane. Both surfaces SHALL validate through the same planner, SHALL use
typed errors, SHALL contain no credentials, and SHALL be guarded by the API
schema snapshot and generated desktop types.

#### Scenario: Assistance plan survives serialization
- **WHEN** a valid assistance query crosses the wire
- **THEN** OS, URL, and command round-trip exactly with no secret-bearing field

#### Scenario: Registered command cannot open an arbitrary URL
- **WHEN** a caller dispatches `locations.open_smb_assist`
- **THEN** core accepts only host/share/optional-pane arguments, derives the URL itself, and opens that validated URL or a matching network Location

#### Scenario: Schema and desktop types stay aligned
- **WHEN** API schema and generated frontend checks run
- **THEN** the query, result, assistance shape, and registered command arguments match the committed contracts

## ADDED Requirements

### Requirement: Saved connection wire form includes SMB

`ConnectionKind` SHALL include `smb`. `ConnectionInfo` and `connections.save`
SHALL carry an optional `share`. SMB rows SHALL set `credential_present` false
and MUST NOT include a password field. The schema snapshot and generated
desktop types SHALL stay aligned.

#### Scenario: SMB connection info round-trips
- **WHEN** a saved SMB connection is queried
- **THEN** kind is `smb`, share is present, and no secret-bearing field exists
