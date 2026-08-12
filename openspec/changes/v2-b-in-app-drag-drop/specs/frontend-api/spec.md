## ADDED Requirements

### Requirement: Index cursor placement can refuse a changed listing
`cursor.to` SHALL accept an optional expected listing generation alongside its view index. When the generation is present and differs from the active tab's current listing generation, core MUST return a typed error carrying the expected and actual generations and MUST leave cursor state unchanged. The check MUST occur before the index is resolved so an in-range index cannot silently name a reordered row. When generation is absent, existing index-only callers SHALL retain their current behavior.

The field and error SHALL remain plain serializable data, and the committed public schema snapshot SHALL record both additions.

#### Scenario: Same index names a different generation
- **WHEN** a caller sends an in-range `cursor.to` index with a generation older than the active listing
- **THEN** core returns the typed generation-mismatch error and does not move the cursor

#### Scenario: Matching generation places the cursor
- **WHEN** a caller sends an in-range index with the active listing generation
- **THEN** core places the cursor on that row

#### Scenario: Index-only callers remain compatible
- **WHEN** an existing caller sends `cursor.to` with only its index
- **THEN** the command retains its existing valid-index and out-of-range behavior

#### Scenario: Schema records the precondition and error
- **WHEN** the public API schema snapshot is generated
- **THEN** it contains the optional generation field and typed mismatch error and matches the committed snapshot
