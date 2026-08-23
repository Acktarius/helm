# hotlist-store Specification

## Purpose
TBD - created by archiving change persist-hotlist. Update Purpose after archive.
## Requirements
### Requirement: Hotlist entries use a versioned typed TOML store
The core SHALL own an injectable `HotlistStore` whose default path is `data_dir()/hotlist.toml`. The v1 document SHALL contain an ordered list of named VPath entries. A missing file SHALL load as an empty list, and a document with no version SHALL be read as the current version. Unsupported versions, duplicate names, malformed TOML, unknown fields, and invalid paths MUST return typed errors rather than an empty list.

#### Scenario: Missing file is a fresh hotlist
- **WHEN** the configured hotlist path does not exist
- **THEN** loading succeeds with zero entries and does not create the file

#### Scenario: Ordered entries round trip
- **WHEN** distinct named paths are saved and loaded through a fresh store handle
- **THEN** their names, typed paths, and insertion order are preserved exactly

#### Scenario: Invalid documents fail loud
- **WHEN** the file has an unsupported version, duplicate name, malformed field, unknown field, or invalid path
- **THEN** loading returns the corresponding typed error and does not substitute an empty list

### Requirement: Hotlist updates are immediate and atomic
An upsert SHALL reload the latest complete document, overwrite an existing name without moving it or append a new name, write a sibling temporary file, and atomically rename it over the target. Success MUST mean the durable file contains the returned entries. A failed write MUST leave the previous file intact, and load MUST ignore a stale temporary sibling.

#### Scenario: Existing name updates in place
- **WHEN** an entry is added under a name already present in the file
- **THEN** its path is replaced without changing that name's list position

#### Scenario: Failed save preserves old data
- **WHEN** an upsert cannot write or rename the replacement document
- **THEN** it returns a typed I/O error and a fresh load still returns the previous complete entries

#### Scenario: Stale temporary file is not data
- **WHEN** a stale hotlist temporary sibling exists beside a valid or missing target
- **THEN** load reads only the target and the next successful save replaces the stale temporary file safely

### Requirement: The store ships a reviewable example
The core crate SHALL include a checked example document matching the current schema and the loader SHALL remain dependency-free beyond the repository's existing serde, TOML, and platform path stack.

#### Scenario: Example parses as current schema
- **WHEN** the checked hotlist example is loaded by the production parser
- **THEN** it succeeds and contains the documented ordered entries

