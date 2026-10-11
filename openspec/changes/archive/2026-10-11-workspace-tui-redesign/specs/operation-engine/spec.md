## ADDED Requirements

### Requirement: Observed conflict decisions are checked at the mutation boundary
The operation engine SHALL optionally accept the generation the caller displayed when resolving a parked conflict. State and generation validation SHALL happen under the same jobs lock as installing `once`/`for_the_rest` and clearing the park. Stale refusal SHALL leave the currently parked target and operation policy intact. The existing unobserved resolver SHALL retain legacy semantics. This does not change journal ordering, replay, physical filesystem identity or generation durability.

#### Scenario: Successful separate read cannot authorize a later collision
- **WHEN** a late ordinary resolution advances the job after the first caller's successful precheck
- **THEN** the first caller's guarded resolve refuses at the jobs lock, leaves the new job park intact and does not overwrite its bytes

#### Scenario: Omitted observation preserves compatibility
- **WHEN** an existing caller resolves without an observed generation
- **THEN** the current parked item is resolved with the existing one-shot/apply-to-all policy
