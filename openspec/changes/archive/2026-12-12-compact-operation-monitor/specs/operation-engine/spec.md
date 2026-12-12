## ADDED Requirements

### Requirement: Explicit live waiting order
The engine SHALL apply a move only between two live waiting job IDs and use the same order for Active and worker admission. Bulk pause SHALL hold waiting jobs and request safe pauses from workers. Resume all SHALL only resume paused live jobs.

#### Scenario: Worker takes a free slot after an explicit move
- **WHEN** a later waiting job is moved ahead of an earlier one
- **THEN** the later job gets the next available slot and no recovery approval is implied
