## ADDED Requirements

### Requirement: MultiRename is a first-class engine request
The operation engine SHALL accept `JobRequest::MultiRename` carrying an ordered
list of `(from, to)` path pairs as **one** job. Planning SHALL expand pairs into
`MoveEntry` items (via VFS rename semantics). When applying a pair would
overwrite a still-present participant source, the plan SHALL insert unique
temporary destinations then final destinations within the same job. Conflict
policy MUST fail closed on unexpected collisions (no silent overwrite).

#### Scenario: MultiRename plans one item per pair
- **WHEN** a MultiRename request with two non-conflicting pairs is scanned
- **THEN** the plan contains MoveEntry items covering both renames in one job

#### Scenario: Participant occupancy uses temps in the same job
- **WHEN** pairs include a swap or chain where a destination is another source
- **THEN** the plan still completes as one job using temporary intermediate
  names and leaves entries at the final destinations
