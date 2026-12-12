## MODIFIED Requirements

### Requirement: Every safely reversible file effect has a semantic inverse
The slot SHALL contain inverse records for successful copy, move, rename,
multi-rename, create-file, make-directory, create-link, pack, and trash effects
when every successful mutating effect can be reversed safely. Skipped, refused,
and never-started items MUST NOT appear as effects. A batch with any successful
irreversible effect MUST be reported as unavailable rather than partly
promised as undoable.

#### Scenario: Copy is reversed
- **WHEN** a completed copy created files and directories without later changes and global undo completes
- **THEN** those created entries are removed leaf-first and unrelated entries remain untouched

#### Scenario: Move is reversed across panes
- **WHEN** a completed move has a free original path and global undo completes
- **THEN** the moved entry, including later edits inside it, is returned to its original path

#### Scenario: Overwrite restores the prior entry
- **WHEN** a completed copy, move, or pack replaced an entry and its produced result still matches the receipt
- **THEN** undo removes that result and restores the exact journal-owned backup

#### Scenario: Trash restores the exact item
- **WHEN** a trash backend returned a restorable receipt and the original path remains free
- **THEN** undo restores that exact trash item to its original path

#### Scenario: Created links are removed
- **WHEN** a completed create-link job made links whose guards still hold and global undo completes
- **THEN** exactly those link nodes are removed and their targets, including everything under a linked folder, remain unchanged

## ADDED Requirements

### Requirement: Link undo removes only the guarded link node
A `LinkCreated` effect SHALL be reversed only through `VfsProvider::remove_link_guarded`, with the guard recorded when the link was created. The reverse job SHALL never use recursive delete for a link and SHALL never follow the link. When the guard no longer holds, the reverse item SHALL fail with a typed stale-state error and leave the path untouched. The guard fails when the path is no longer the same link node, a symbolic link or junction now stores another target, or a hard link is now the file's only name. A create-link job whose provider returned no guard SHALL replace the slot with an unavailable descriptor and a short plain reason, and no weaker check SHALL be substituted.

#### Scenario: Hard link whose original was deleted is kept
- **WHEN** a hard link was created, its original name was then deleted, and global undo runs
- **THEN** undo fails with a typed stale-state error and the file remains at the link path

#### Scenario: Retargeted symbolic link is kept
- **WHEN** a created symbolic link was replaced by another symbolic link at the same path to a different target, and global undo runs
- **THEN** undo fails with a typed stale-state error and the replacement link remains
