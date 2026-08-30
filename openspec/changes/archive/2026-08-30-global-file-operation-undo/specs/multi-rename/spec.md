## MODIFIED Requirements

### Requirement: Undo is one reverse MultiRename job
After a MultiRename job completes with reversible effects, the operation engine SHALL
place its inverse pairs in the workspace-global undo slot rather
than a private multi-rename slot. `file.undo` SHALL submit one reverse job with
those pairs. `file.multi_rename.undo` SHALL remain a compatibility alias that
works only while that multi-rename still owns the global slot. Missing,
replaced, busy, or spent undo MUST fail with a typed error and MUST NOT submit
a job.

#### Scenario: Undo restores original names
- **WHEN** a successful multi-rename owns the global slot and `file.undo` completes cleanly
- **THEN** the previously renamed entries exist under their original basenames

#### Scenario: Undo without prior apply fails closed
- **WHEN** global or compatibility undo is dispatched with no applicable ready slot
- **THEN** the command fails with a typed error and no job is submitted

#### Scenario: Newer action replaces multi-rename undo
- **WHEN** another mutating job completes after multi-rename and owns the global slot
- **THEN** the prior multi-rename cannot be reversed through its compatibility alias
