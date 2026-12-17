## ADDED Requirements

### Requirement: Result windows carry bounded content context
FindResults SHALL include an optional single-line match excerpt for positive text hits, captured from the matching scan buffer with at most 192 source bytes per hit. Building result windows SHALL NOT open files. The excerpt SHALL be absent for name-only and negated hits. Preview SHALL remain lazy.

#### Scenario: Positive match across chunks
- **WHEN** a match spans a read boundary
- **THEN** the result includes matched text from the overlap buffer with its original case and position
