## ADDED Requirements

### Requirement: Find reports elapsed time and content work
FindStatus SHALL report monotonic elapsed milliseconds and freeze them at settlement. Content searches SHALL count discovered content checks and finished checks separately from visited entries, flag whether discovery has finished and avoid an extra traversal.

#### Scenario: An outstanding read
- **WHEN** two matching candidates have been listed and only one check has finished
- **THEN** the counters are one processed and two discovered, regardless of hit count

#### Scenario: A settled session
- **WHEN** the session is queried again after completion, stop or failure
- **THEN** elapsed time remains unchanged
