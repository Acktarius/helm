## MODIFIED Requirements

### Requirement: Headless discover product surface
Helm SHALL expose a discover command in core and `helm-cli`. The registered core
`locations.discover` command SHALL run the injected discovery probe, deduplicate and
deterministically sort results, cap the stored candidate set at 128 entries, and replace
a workspace-owned cached snapshot containing candidates plus typed partial errors. A
bounded workspace query SHALL expose that cache without opening sockets or registering
Locations. CI and product loops MUST prove discovery via a fixture/fake probe, not live
multicast.

#### Scenario: CLI discover with fixture
- **WHEN** `helm-cli discover` runs with a discovery fixture containing one SMB and one SFTP service
- **THEN** both appear in the output and the process exits successfully

#### Scenario: Command publishes a bounded observable snapshot
- **WHEN** `locations.discover` runs against a fake containing duplicates, more than 128 unique candidates, and a per-type error
- **THEN** the next discovery query returns at most 128 unique deterministically ordered candidates plus the typed error

#### Scenario: Discover does not auto-register Locations
- **WHEN** discover lists a service
- **THEN** `locations.list` is unchanged unless the operator separately connects or an OS mount already exists

#### Scenario: Query does not browse
- **WHEN** the cached discovery snapshot is queried repeatedly
- **THEN** the injected probe call count does not increase
