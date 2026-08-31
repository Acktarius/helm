## ADDED Requirements

### Requirement: Broader LAN discovery merges independent bounded backends

The native DNS-SD probe SHALL browse `_afpovertcp._tcp`, `_nfs._tcp`,
`_webdav._tcp`, `_webdavs._tcp`, `_ftp._tcp`, and `_device-info._tcp` in
addition to the existing SMB and SFTP types under one shared deadline. Production
LAN discovery SHALL run DNS-SD and WS-Discovery concurrently behind one
`DiscoveryProbe`, merge and deterministically deduplicate their services and typed
errors, and return within one caller-provided timeout. A service-type or protocol
failure MUST NOT discard successful records from another type or backend.

#### Scenario: All DNS-SD families share one bounded browse
- **WHEN** native DNS-SD discovery starts
- **THEN** it requests all eight supported service types concurrently and returns their resolved records within the one explicit timeout

#### Scenario: One DNS-SD type fails beside successful types
- **WHEN** browsing one added service type fails while another type resolves a service
- **THEN** the snapshot keeps the resolved service and reports the failed type as a typed partial error

#### Scenario: Protocol snapshots merge without extending the deadline
- **WHEN** DNS-SD and WS-Discovery both run for one production browse
- **THEN** they execute concurrently, return within one timeout bound, and expose both successful record sets in deterministic order

#### Scenario: One protocol backend fails beside another success
- **WHEN** WS-Discovery fails and DNS-SD returns a service, or the reverse occurs
- **THEN** the merged snapshot keeps the successful service and reports the failed backend error

#### Scenario: Duplicate records collapse deterministically
- **WHEN** child probes return repeated records with the same service identity and endpoint
- **THEN** the merged snapshot contains one stable record for that identity and endpoint

#### Scenario: CLI remains one bounded merged browse
- **WHEN** `helm-cli discover` runs without a fixture
- **THEN** it invokes the production composite once, prints its merged bounded result, and exits

