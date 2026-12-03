## ADDED Requirements

### Requirement: Link jobs never replace an occupant
A create-link job SHALL accept only the ask, skip, rename and fail policies. A create-link job submitted with overwrite or overwrite-older SHALL be refused with a typed invalid-policy error before it is queued. When a link job parks on ask, the decisions offered SHALL exclude overwrite. Rename and supplied-name resolution SHALL behave as for other jobs. Because link creation fails natively on an occupied path, a collision appearing after the scan SHALL be detected at creation time and handled by the job's policy. It SHALL never be replaced.

#### Scenario: Overwrite policy is refused for links
- **WHEN** a create-link job is submitted with the overwrite policy
- **THEN** submission returns a typed invalid-policy error and no job is queued

#### Scenario: Parked link collision offers no overwrite
- **WHEN** a create-link job under ask meets an existing entry at a link path
- **THEN** the job parks, the available decisions are skip, rename, rename with a supplied name and abort, and the existing entry is unchanged

#### Scenario: Rename places the link beside the occupant
- **WHEN** a create-link job under rename meets an existing `notes.txt` in the link folder
- **THEN** the link is created under the deterministic renamed name and `notes.txt` is unchanged
