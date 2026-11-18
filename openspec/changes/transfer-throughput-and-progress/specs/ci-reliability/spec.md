## ADDED Requirements

### Requirement: Small-file transfer performance has a named budget
The existing CLI benchmark entry point SHALL provide a named small-file copy case with verified output and a documented throughput budget. Measurements SHALL identify workload, native host/reference, minimum, median and spread. Shared-host comparisons SHALL alternate old/new/reference runs in one session; unit tests SHALL assert work counts rather than elapsed time.

#### Scenario: The small-file budget is checked
- **WHEN** the named small-file case runs with budget checking
- **THEN** it verifies the copy result, reports throughput against the documented floor and fails when the floor is missed
