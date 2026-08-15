## ADDED Requirements

### Requirement: Drive entries expose optional native capacity

Each successfully enumerated OS drive or mount SHALL carry optional raw `total_bytes` and `available_bytes`. Unix probes MUST obtain current-caller availability from `statvfs`; Windows probes MUST use the native disk-free-space API. Both values MUST be present together or absent together, and capacity probing MUST follow the existing drive-cache read/refresh lifecycle rather than polling independently.

#### Scenario: Native probe reports known capacity
- **WHEN** a capacity query succeeds for an enumerated drive
- **THEN** its entry contains total bytes and bytes available to the current caller

#### Scenario: Repeated reads reuse capacity
- **WHEN** the same drive cache is read repeatedly without refresh
- **THEN** neither enumeration nor capacity is queried again

#### Scenario: Refresh replaces capacity
- **WHEN** an explicit drive refresh observes changed available bytes
- **THEN** the refreshed entry contains the new value

### Requirement: Capacity failures preserve usable drives

A capacity-query failure MUST NOT remove an otherwise successfully enumerated and listable drive. The entry SHALL remain with both capacity fields absent, and the snapshot SHALL contain a typed per-drive capacity error. A sibling failure MUST NOT clear capacity values from successful entries.

#### Scenario: One space query fails
- **WHEN** two drives enumerate and one capacity query fails
- **THEN** both drives remain, the successful drive has capacity, and the failed drive has unknown capacity plus one typed error

### Requirement: CLI presents drive capacity

`helm-cli drives` SHALL print each matching root with a stable human-readable capacity suffix. Known capacity SHALL state available space and total space; unknown capacity SHALL be explicit. Existing kind and require-network filtering MUST still select the same entries.

#### Scenario: Known fixture capacity is visible
- **WHEN** `helm-cli drives` runs against a fixture entry with known total and available bytes
- **THEN** stdout includes that root and an `available free of total` capacity description

#### Scenario: Missing fixture capacity is honest
- **WHEN** a fixture entry omits capacity fields
- **THEN** stdout includes that root and says its space is unknown
