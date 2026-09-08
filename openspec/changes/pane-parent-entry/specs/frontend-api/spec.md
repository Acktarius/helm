## ADDED Requirements

### Requirement: The wire marks the parent entry
`Row` SHALL carry a boolean flag identifying the parent entry, so no consumer
distinguishes it by matching the literal name `".."`. The flag SHALL default to
false for every enumerated entry, keeping the addition backward-compatible for
readers that ignore it. The window SHALL remain a homogeneous array of `Row` —
the parent entry SHALL NOT be a separate variant or a sibling field — so
virtualization, cursor arithmetic and drag sources keep operating on one row
type. The addition SHALL be recorded by the schema snapshot guard like every
other wire change.

#### Scenario: The flag is present and false for enumerated entries
- **WHEN** a bounded window is read over a directory
- **THEN** every content row reports the flag as false, and only the parent entry reports it true

#### Scenario: A consumer never needs the name to identify it
- **WHEN** a consumer must exclude the parent entry from an operation
- **THEN** the flag is sufficient to identify it, and the entry's rendered name is presentation rather than protocol

#### Scenario: The addition is snapshot-guarded
- **WHEN** the schema snapshot is regenerated
- **THEN** the new field appears in the recorded snapshot and the guard fails on an unrecorded change
