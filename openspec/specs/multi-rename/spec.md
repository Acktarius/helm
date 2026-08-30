# multi-rename Specification

## Purpose
TBD - created by archiving change phase-6-multi-rename. Update Purpose after archive.
## Requirements
### Requirement: Multi-rename preview is computed in core without writes
Helm SHALL compute a live multi-rename preview in core from an ordered list of
source basenames and `MultiRenameRules` (literal search/replace, `[C]` counter
with start/step/width, and case transform none|upper|lower|title). Preview
MUST NOT perform VFS writes. Each row SHALL report the proposed destination
basename and a status of Ok, Unchanged, Collision, or Invalid.

#### Scenario: Search replace and counter produce new names
- **WHEN** preview runs on basenames `a.txt`, `b.txt` with replace template
  containing `[C]` (start 1, step 1, width 2) and a search/replace that yields
  distinct names
- **THEN** the preview rows list the expanded destinations in selection order
  and no filesystem mutation occurs

#### Scenario: Duplicate destinations are Collision
- **WHEN** rules would map two sources to the same destination basename
- **THEN** those rows are marked Collision

#### Scenario: Existing non-participant destination is Collision
- **WHEN** a proposed destination already exists under the parent directory and
  is not one of the sources being renamed
- **THEN** that row is marked Collision

### Requirement: Apply is one MultiRename engine job
Applying a multi-rename SHALL submit a single `JobRequest::MultiRename` with
ordered `(from, to)` VPaths derived from the active selection (or chosen
paths) and validated preview. Apply MUST refuse when any row is Collision or
Invalid. No-op (Unchanged) pairs MAY be omitted from the job. The engine SHALL
execute renames via `VfsProvider::rename` (MoveEntry plan items), using
temporary intermediate names within the same job when a destination is still
occupied by a participant source.

#### Scenario: Selection renames as one job
- **WHEN** `file.multi_rename.apply` runs on a valid non-colliding preview for
  two selected files
- **THEN** exactly one MultiRename job is submitted and both files exist under
  their new names after clean completion

#### Scenario: Apply refuses collisions
- **WHEN** preview contains a Collision or Invalid row
- **THEN** apply fails with a typed error and no MultiRename job is submitted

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

### Requirement: Multi-rename works on selection via VFS rename
Multi-rename SHALL operate on the workspace selection (`chosen_paths`), same
as other batch file ops, and MUST go through the operation engine / VFS rename
path so local, archive, and remote providers that support rename share one
implementation. An empty selection MUST be refused rather than renaming the
whole directory.

#### Scenario: Empty selection refused
- **WHEN** apply is dispatched with nothing chosen
- **THEN** the command fails with a typed error and no job is submitted

