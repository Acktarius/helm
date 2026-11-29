## ADDED Requirements

### Requirement: Unpack and TestArchive are first-class engine requests
The operation engine SHALL support `JobRequest::Unpack` and `JobRequest::TestArchive` with ordinary job lifecycle events, pause/resume/cancel handling, byte progress, per-item error recording, and bounded observation windows. Completed `Unpack` jobs on providers with strong undo proofs SHALL produce semantic undo receipts removing created extracted files/folders; `TestArchive` is read-only and SHALL NOT replace the global undo slot.

#### Scenario: Unpack job supports cancellation and undo
- **WHEN** an `Unpack` job completes cleanly on a local NTFS/Linux directory and `file.undo` runs
- **THEN** the extracted entries are removed without disturbing unrelated pre-existing files

#### Scenario: TestArchive does not disturb global undo
- **WHEN** a reversible copy owns the global undo slot and `TestArchive` runs afterward
- **THEN** the prior copy remains undoable after `TestArchive` completes
