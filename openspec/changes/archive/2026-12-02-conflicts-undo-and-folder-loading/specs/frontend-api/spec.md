## ADDED Requirements

### Requirement: Conditional conflict answers and pane source identities cross the shared boundary
The shared frontend API SHALL expose OverwriteOlder as a conflict policy and decision, optional availability for that answer, and an optional source identity on bounded pane chrome that matches the corresponding listing/find window. Missing optional values from older observations SHALL remain readable and SHALL NOT authorize the new answer. Existing enum values and journal decisions SHALL retain their meaning. All shipped frontends SHALL consume the updated contract together; older clients are not promised support for the new enum value.

#### Scenario: Legacy observation remains readable
- **WHEN** an observation omits conditional availability or chrome source identity
- **THEN** it still deserializes and the frontend does not invent support for OverwriteOlder

#### Scenario: Current pane identity is coherent
- **WHEN** current core returns pane chrome for a directory or fed find session
- **THEN** its source identity matches that session's bounded listing window
