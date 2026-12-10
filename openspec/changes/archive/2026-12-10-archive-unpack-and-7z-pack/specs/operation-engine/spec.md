## ADDED Requirements

### Requirement: Unpack and TestArchive are first-class engine requests
The operation engine SHALL support `JobRequest::Unpack` and `JobRequest::TestArchive` with ordinary job lifecycle events, pause/resume/cancel handling, byte progress, per-item error recording, and bounded observation windows. Completed `Unpack` jobs on providers with strong undo proofs SHALL push one semantic undo entry onto the undo stack (clearing the redo stack like any other reversible job) that removes the created extracted files/folders; `TestArchive` is read-only and SHALL NOT push, replace, or clear any undo or redo entry.

#### Scenario: Unpack job supports cancellation and undo
- **WHEN** an `Unpack` job completes cleanly on a local NTFS/Linux directory and `file.undo` runs
- **THEN** the extracted entries are removed without disturbing unrelated pre-existing files

#### Scenario: TestArchive does not disturb undo or redo
- **WHEN** a reversible copy is on top of the undo stack, an earlier job is on the redo stack, and `TestArchive` runs afterward
- **THEN** after `TestArchive` completes the copy is still the next `file.undo` and the redo entry is still available
