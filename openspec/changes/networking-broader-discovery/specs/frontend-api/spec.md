## MODIFIED Requirements

### Requirement: Cached discovery candidates are readable over the wire API
The API SHALL expose workspace-scoped `Query::DiscoveredLocations` and a matching
result containing at most 128 candidates plus bounded typed browse errors. Each
candidate SHALL carry instance name, service identifier, host, port, one of the
additive SMB/SFTP/OS-mount/external advisory kinds, optional correlated Location
id, and a core-owned next-step hint. A matching device-info record MAY improve the
candidate's human label but MUST NOT appear as a standalone candidate. The query
MUST read only the latest workspace cache, MUST NOT perform discovery, MUST contain
no credentials, and MUST fail with typed `NoWorkspace` when no workspace is open.
The complete additive shape SHALL be schema-snapshot guarded and transport-neutral.

#### Scenario: Cached candidates survive serialization
- **WHEN** a workspace cache contains SFTP, correlated SMB, OS-mount, and external-client candidates
- **THEN** the query round-trip preserves their typed kinds, host/port values, optional Location id, core hint, and no secret material

#### Scenario: Device info enriches a matching host only
- **WHEN** a service and a device-info record share one normalized host and the device-info TXT map contains a non-empty model or vendor value
- **THEN** the service candidate uses the improved human label and no device-info candidate is returned

#### Scenario: Unmatched device info is not a candidate
- **WHEN** a device-info record has no supported service on the same normalized host
- **THEN** it produces no cached candidate

#### Scenario: Partial errors cross beside successes
- **WHEN** a discovery run records successful candidates and a per-service or per-protocol browse error
- **THEN** the query returns both in one bounded result rather than converting the partial error into a failed query

#### Scenario: No workspace rejects discovery query
- **WHEN** a consumer queries discovered locations without a workspace
- **THEN** the API returns typed `NoWorkspace`

#### Scenario: Schema guards discovery shapes
- **WHEN** API schema snapshot tests run
- **THEN** the discovery query, result, all candidate kinds, candidate fields, and typed error fields match the committed snapshot

