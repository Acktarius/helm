## ADDED Requirements

### Requirement: Optional staged read-back before publication
`VfsProvider` SHALL advertise an optional `staged_readback` capability, false by default and path-honest through the mounted facade. A provider advertising it SHALL implement `WriteHandle::finish_after_check(check)`. The provider makes the accepted, staged bytes readable as a bounded chunk stream, passes that stream to the caller's check, and publishes atomically only if the check returns a match. A mismatch, a read error, an interrupt from the check, or any provider failure SHALL abandon the staged artefact and leave the destination exactly as it was. Publication after a match SHALL give the same guarantees and proof as `finish_with_proof`, including no-overwrite and backup semantics. Read-back SHALL NOT expose the staging name in listings. A handle poisoned by a failed write SHALL refuse `finish_after_check` without reading.

#### Scenario: Default is unsupported
- **WHEN** a provider without a read-back implementation is asked for its capabilities
- **THEN** `staged_readback` is false, and `finish_after_check` reports unsupported without publishing

#### Scenario: Local staged bytes are read back before publish
- **WHEN** `LocalProvider` writes a file and the check reads every staged byte and returns a match
- **THEN** the destination is published with exactly those bytes, and the check observed the staged content before the destination existed

#### Scenario: A rejected check publishes nothing
- **WHEN** the check returns a mismatch for a write that would replace an existing file
- **THEN** the existing file is unchanged and no staging artefact remains

#### Scenario: SFTP reads the remote staging file
- **WHEN** the SFTP provider finishes a write with a check against the test SFTP fixture
- **THEN** the check receives the remote staged bytes, and the final path appears only after a match
