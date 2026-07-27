## ADDED Requirements

### Requirement: Local provider implements the write side
`LocalProvider` SHALL implement `write`, `read`, `mkdir`, `delete` (both `DeleteMode`s) and `rename` against a real filesystem, reporting each through `Capabilities`, and SHALL pass the shared conformance suite.

#### Scenario: A file round-trips through the real filesystem
- **WHEN** content is written to a path and read back
- **THEN** the bytes match exactly, and the file exists on disk with that content

#### Scenario: Capabilities reflect the implemented set
- **WHEN** `capabilities()` is queried
- **THEN** the write-side flags it reports true are exactly those the conformance suite passes

### Requirement: Publish is atomic on a real filesystem
`LocalProvider` SHALL make a destination observable only when its content is complete, by writing to a temporary on the **same filesystem** as the destination and renaming into place. A temporary left by an abandoned write MUST NOT be observable as an ordinary entry at the destination's name.

Choosing the temporary's location is precisely why this obligation belongs to the provider: a rename is only atomic within a filesystem, and only the provider knows where the destination actually lives.

#### Scenario: An abandoned write leaves no file at the destination
- **WHEN** a write is abandoned partway
- **THEN** the destination path does not exist

#### Scenario: Overwriting preserves the original until completion
- **WHEN** a write replacing an existing file fails partway
- **THEN** the original file is still present with its original content

### Requirement: Hostile filenames are written, not only listed
Every write-side operation SHALL be exercised against the hostile-filename fixture library, honouring its per-OS applicability flags. Creating such a name is a distinct problem from listing one: a name that enumerates correctly may be uncreatable, may be silently normalised, or may collide with an existing entry on a case-insensitive filesystem.

#### Scenario: A hostile name survives a write-read round trip
- **WHEN** a file is created whose name comes from the fixture library and is applicable to this OS, then listed and read back
- **THEN** the name round-trips exactly and the content matches

#### Scenario: A case-collision is not a silent overwrite
- **WHEN** a write targets a name differing only in case from an existing entry on a case-insensitive filesystem
- **THEN** the outcome matches the documented contract rather than silently replacing the other file

### Requirement: Windows long paths are supported on write
Write-side operations SHALL work for paths exceeding the legacy Windows length limit, consistent with the existing read-side handling.

#### Scenario: A long destination path is writable
- **WHEN** a file is written at a path longer than the legacy limit on Windows
- **THEN** the operation succeeds and the file is readable at that path
