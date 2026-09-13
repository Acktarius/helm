## ADDED Requirements

### Requirement: CLI drives network catalogue routes through production commands
The workspace CLI SHALL query/filter/page the catalogue, enter Network/Server routes, choose mounts and open endpoints through shared commands. Tests SHALL use FakeDiscovery, fake OS opener/drives and fixture shares with distinct marker contents; they SHALL assert route identity, real listing content, unchanged siblings, bounds and stale response refusal.

#### Scenario: Distinct shares end to end
- **WHEN** the actual CLI opens Storage then Public while Storage remains mounted
- **THEN** each window contains its own marker and both mounts remain distinct

#### Scenario: Non-file command refusal
- **WHEN** CLI executes copy while Network is active
- **THEN** no job is submitted and a typed unavailable reason is returned
