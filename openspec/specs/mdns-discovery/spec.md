# mdns-discovery Specification

## Purpose
LAN service discovery via mDNS/DNS-SD (`_smb._tcp`, `_sftp-ssh._tcp`) behind a portable platform probe, with FakeDiscovery for CI and a headless discover product surface.
## Requirements
### Requirement: Discovery probe lives behind a portable platform trait
`helm-platform` SHALL expose LAN service discovery behind a portable
`DiscoveryProbe` trait that returns a snapshot of discovered services (instance
name, DNS-SD service type, host, port, optional non-secret TXT map) plus typed
per-browse errors. Production MAY use a native mDNS/DNS-SD implementation;
tests and CI MUST be able to inject a fixture-backed fake that never opens
network sockets. All `#[cfg(target_os)]` / multicast socket code for discovery
MUST live in `helm-platform`.

#### Scenario: FakeDiscovery returns fixture services
- **WHEN** a FakeDiscovery probe is loaded with fixture entries for SMB and SFTP
- **THEN** a browse returns both services with the fixture host/port fields and
  performs no network I/O

#### Scenario: Partial browse failure does not drop successes
- **WHEN** browsing one service type fails and the other succeeds
- **THEN** the snapshot still includes the successful services and reports the
  failure as a typed error

### Requirement: Browse SMB and SFTP DNS-SD types
A native discovery probe SHALL browse at least `_smb._tcp` and `_sftp-ssh._tcp`
(mDNS domain as required by the library, e.g. `.local.`). A browse MUST accept
an explicit timeout and MUST NOT hang indefinitely when the network is silent.

#### Scenario: Timeout completes with empty LAN
- **WHEN** a native browse runs with a short timeout and no services respond
- **THEN** the call returns within the timeout bound with an empty or
  partial service list and without panicking

#### Scenario: Resolved service carries host and port
- **WHEN** a service is resolved during browse
- **THEN** the snapshot entry includes a usable host (or address) and port for
  that instance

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

