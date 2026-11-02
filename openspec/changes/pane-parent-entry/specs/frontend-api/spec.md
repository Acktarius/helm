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

### Requirement: The window reports whether it leads with the parent entry
`WindowResult` SHALL carry a boolean `has_parent_entry`, defaulting to false,
that is true exactly when view index 0 of the window's view is the pinned
parent entry. Because `total` counts content entries only, the view length a
consumer sizes for SHALL be `total` plus one when `has_parent_entry` is true.
Every other index the window contract carries — the requested offset,
`cursor_index`, range endpoints and reveal targets — SHALL be a view index that
counts the parent entry. Find-results windows SHALL always report false.

#### Scenario: A non-root window reports the extra row
- **WHEN** a window is read over a non-root directory containing nine entries
- **THEN** `has_parent_entry` is true, `total` is nine, and a window starting at offset zero returns the parent entry followed by the content rows

#### Scenario: Root and find windows report none
- **WHEN** a window is read over a provider root, or over a find session's results
- **THEN** `has_parent_entry` is false and no row reports the parent-entry flag
