## ADDED Requirements

### Requirement: Prepared admission preserves durable acceptance
Request encoding MAY be prepared before confirmation without queuing a job, changing the durable queue or mutating source/destination storage. Accepting that prepared request SHALL durably record its exact intent before returning a job id. The worker SHALL scan and durably commit its complete plan before any item mutates storage. A prepared request SHALL belong to its originating engine and be consumable at most once. Existing journal readers and native path fidelity SHALL remain compatible.

#### Scenario: Preview is abandoned
- **WHEN** a prepared transfer is cancelled without confirmation
- **THEN** no job or durable queue record is created and storage is untouched

#### Scenario: Accepted intent survives before preparation finishes
- **WHEN** a process stops after prepared admission returns but before its worker commits the plan
- **THEN** recovery retains the exact accepted request, waits for explicit resume and can prepare it again

#### Scenario: Journal write fails during acceptance
- **WHEN** durable recording of a prepared request fails
- **THEN** acceptance returns an error and no job executes
