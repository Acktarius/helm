## MODIFIED Requirements

### Requirement: A caller can resolve a collision with a supplied name and a failure with a failure decision
The API SHALL carry a caller-supplied destination name on a conflict resolution,
and SHALL expose a resolution for a job parked on an item failure carrying one of
retry, retry with administrator rights, skip, skip-all or abort. Both SHALL address
the job by identifier and SHALL be plain serialisable data, consistent with the
existing rule that a parked job is resolved by a command and never by a callback.
The failure decisions reported for a parked item SHALL carry the availability of
retry with administrator rights as an additive field that is absent from older
observations.

The supplied-name resolution SHALL NOT be able to carry apply-to-all, and the
type SHALL make that unrepresentable rather than validating it at runtime.

#### Scenario: A supplied name reaches the engine
- **WHEN** a frontend resolves a collision with a name the user typed
- **THEN** the command carries the job identifier and that name as data

#### Scenario: A failure decision reaches the engine
- **WHEN** a frontend resolves a job parked on a failure
- **THEN** the command carries the job identifier and one of retry, retry with
  administrator rights, skip, skip-all or abort

#### Scenario: The impossible combination does not typecheck
- **WHEN** a caller attempts to construct a supplied-name resolution marked
  apply-to-all
- **THEN** no such value can be constructed

#### Scenario: Older observations omit the elevated decision
- **WHEN** a parked-failure observation serialized before this change is read
- **THEN** it deserializes with the elevated decision absent, which callers treat as unavailable

## ADDED Requirements

### Requirement: Elevated retry is plain data with typed results
The API SHALL expose a command that requests an elevated retry for one job — its current parked failure or a bounded selection of recorded failures by index — with a dry-run flag and an optional expected digest. A dry run SHALL return a plan: the manifest digest, the action count, a window of at most 128 actions, the ineligible items with typed reasons, and the number of consent prompts needed. An apply SHALL return the elevated job id. Job and failure queries SHALL expose each failure's elevation eligibility, the linked elevated job, the consent outcome and item outcomes as typed enums. All new types SHALL be additive, carry no secrets, and be covered by the API snapshot.

#### Scenario: Dry run returns a bounded plan
- **WHEN** a caller requests a dry run over 500 eligible failures
- **THEN** the result reports 500 actions, at most 128 of them in the window, the digest and one prompt, and no job is created

#### Scenario: A window larger than the bound is refused
- **WHEN** a caller asks for a plan window longer than 128 actions
- **THEN** the request is refused with the existing window-length error and allocates nothing for it

#### Scenario: Outcomes are typed
- **WHEN** an elevated job ends after consent was declined
- **THEN** the job query reports the consent outcome `ConsentDeclined` and each item outcome `NotAttempted` as enum values, not free text
