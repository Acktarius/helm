## MODIFIED Requirements

### Requirement: Retention is clamped

A lease's `retainUntil` SHALL be clamped between the effective keep time and the policy limit. The effective keep time SHALL use the shared default for the folder's type unless its managed location declares a keep time for that type. A lease `pin` SHALL protect the folder and SHALL be shown as a producer pin in the report.

#### Scenario: Excessive retention

- **WHEN** a lease asks for a retention beyond the policy limit
- **THEN** the report shows the policy limit as the effective retention and says it was clamped

#### Scenario: Location-specific keep time

- **WHEN** two managed locations contain folders of the same type and one location has its own keep time for that type
- **THEN** only matching folders in that location use the location's keep time as their lower retention bound
