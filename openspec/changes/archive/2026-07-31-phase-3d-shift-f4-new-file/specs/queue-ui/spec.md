## MODIFIED Requirements

### Requirement: Desktop file operations use Ask
Desktop-submitted copy, move, rename, make-directory, permanent-delete, and trash jobs that collide or need conflict policy SHALL use `ConflictPolicy::Ask` where the operation engine applies conflict policy. Trash items that cannot be accepted by the OS trash fail as item errors rather than conflict parks.

**Exception — create-file:** desktop-submitted create-file jobs SHALL use `ConflictPolicy::Fail`. An existing name MUST fail the item without opening the conflict card.

#### Scenario: A copy still parks under Ask
- **WHEN** the desktop submits a copy that hits an unpredicted collision
- **THEN** the job reaches `AwaitingDecision` and the hybrid conflict card can open

#### Scenario: Trash refusal is an item failure
- **WHEN** the desktop submits trash for a path the platform refuses
- **THEN** the job records a failure for that path and does not open a conflict card for it

#### Scenario: Create-file collision fails without Ask
- **WHEN** the desktop submits create-file for a name that already exists
- **THEN** the job records a failure for that path and does not open the conflict card
