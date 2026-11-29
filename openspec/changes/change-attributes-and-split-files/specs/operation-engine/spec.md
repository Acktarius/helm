## ADDED Requirements

### Requirement: ChangeAttributes, SplitFile, and CombineFiles are first-class engine jobs
The operation engine SHALL execute `JobRequest::ChangeAttributes`, `JobRequest::SplitFile`, and `JobRequest::CombineFiles` with standard lifecycle, progress, pause/resume/cancel, and `ConflictPolicy` semantics. `ChangeAttributes` SHALL record a concise unavailable-undo barrier upon completion; `SplitFile` and `CombineFiles` SHALL produce undo receipts for newly created outputs on providers with strong undo proofs.

#### Scenario: SplitFile completion is undoable on a proof-capable local provider
- **WHEN** `SplitFile` creates three part files on a local NTFS/Linux directory and `file.undo` runs
- **THEN** the created part files are removed while the original source file remains untouched
