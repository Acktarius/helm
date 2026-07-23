# listing-engine Specification

## Purpose
TBD - created by archiving change phase-0-bedrock. Update Purpose after archive.
## Requirements
### Requirement: Windowed listing with stable order
`helm-core` SHALL enumerate a `VfsProvider` path into an in-memory table and expose `query_window(offset, len) → WindowResult` with stable default order: directories first, then files, lexicographic by name within each group.

#### Scenario: Window subset and bound
- **WHEN** `query_window` is called with offset and len
- **THEN** returned rows are a contiguous stable-ordered subset of the listing and `rows.len() ≤ len`

### Requirement: Faults propagate without panic
Listing-engine failures originating from the provider MUST surface as typed core errors and MUST NOT panic.

#### Scenario: FakeVfs fault through core
- **WHEN** `FakeVfs` injects a list error and core enumerates that path
- **THEN** core returns a typed error to the caller

