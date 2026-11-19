## ADDED Requirements

### Requirement: Arrival identity enrichment is bounded and off-lock
Operation cursor reconciliation MAY request identity for one listed arrival. Such requests SHALL run provider I/O outside listing and workspace locks, retain at most 16 probe slots per listing, and deduplicate pending probes for the same epoch, slot stamp and generation. A result SHALL bind only while all three still match. An unsupported observation SHALL fail closed, and ordinary panel reads SHALL NOT probe unrelated entries.

#### Scenario: A probe finishes after a listing change
- **WHEN** identity observation completes after its slot, enumeration epoch or listing generation changed
- **THEN** it cannot attach identity evidence to the stale observation's replacement
