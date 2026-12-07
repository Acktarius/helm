# operation-undo Specification

## Purpose
TBD - created by archiving change global-file-operation-undo. Update Purpose after archive.

## Requirements

### Requirement: Undo is one global single-step action
Helm SHALL maintain one workspace-global undo slot for the latest completed
mutating job by submission sequence. The slot MUST NOT depend on the active
pane, cursor, tab, or frontend. Undo MUST be unavailable while any mutating
job is active, parked, paused, or recovered.

#### Scenario: Focus changes do not change undo ownership
- **WHEN** a copy from the left pane to the right pane completes and focus moves to either pane
- **THEN** global undo still names and targets that copy job

#### Scenario: Concurrent jobs use submission order
- **WHEN** two mutating jobs were submitted in order and both have reached terminal states
- **THEN** the later-submitted job owns the single undo slot regardless of completion timing

### Requirement: Every safely reversible file effect has a semantic inverse
The slot SHALL contain inverse records for successful copy, move, rename,
multi-rename, create-file, make-directory, pack, and trash effects when every
successful mutating effect can be reversed safely. Skipped, refused, and
never-started items MUST NOT appear as effects. A batch with any successful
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

### Requirement: Irreversible actions are explicit undo barriers
Permanent delete and every other irreversible action SHALL be explicit undo barriers.
Provider-delete fallback from trash, external-editor changes, and any effect without a complete safe inverse SHALL replace the
slot with an unavailable descriptor naming the reason. `file.undo` MUST NOT
skip that descriptor to alter an older action.

#### Scenario: Permanent delete cannot be undone
- **WHEN** `file.delete_permanent` completes and the user invokes global undo
- **THEN** Helm returns a typed unavailable error stating that permanent delete cannot be undone and submits no reverse job

#### Scenario: Unsupported trash restore is honest
- **WHEN** trash succeeds but its backend cannot return an exact restore receipt
- **THEN** the slot reports that in-app undo is unavailable while preserving the original trash success

### Requirement: Undo refuses stale or colliding state
Before reversing, Helm SHALL check every destructive inverse against its
recorded proof and every restore/relocation destination for collision. It
MUST refuse rather than delete a changed result, replace an occupied original
path, infer identity from a filename, or offer a force-overwrite path.

#### Scenario: Changed copied file is preserved
- **WHEN** a copied output changes after the copy completes and undo is invoked
- **THEN** undo fails with a typed stale-state error and the changed output remains byte-identical

#### Scenario: Recreated source blocks move undo
- **WHEN** a new entry occupies the original source path after a move
- **THEN** undo refuses before moving the destination entry and both entries remain untouched

### Requirement: Undo runs once as a journaled reverse job
`file.undo` SHALL durably consume a ready slot and submit one reverse job
through the ordinary operation engine. The reverse job SHALL use ordinary
progress, checkpoint, error, event, crash-recovery, and listing-invalidation
contracts. It MUST NOT arm redo or a second undo slot.

#### Scenario: One command submits one reverse job
- **WHEN** a ready global slot is invoked
- **THEN** exactly one reverse job is submitted and the slot becomes spent after durable submission

#### Scenario: Restart recovers an interrupted inverse
- **WHEN** the process stops after some inverse items checkpoint and the queue reopens
- **THEN** completed inverse items are not repeated and the remaining inverse work stays recovered until explicit resume

### Requirement: Partial original outcomes use actual successful effects
A cancelled or `CompletedWithErrors` original job SHALL become undoable only
when it changed at least one item and every successful mutating effect has a
safe inverse. The reverse plan SHALL contain those successful effects only.

#### Scenario: Failed items add no inverse work
- **WHEN** a copy completes with one successful item and one refused item
- **THEN** undo reverses only the successful copied item and does not touch the refused source or destination

### Requirement: Unsupported inverse operations explain recovery concisely
A completed rename or trash action without safe inverse support SHALL replace Undo with an unavailable barrier and a short actionable reason. On Windows and Linux, trash without an exact receipt SHALL name Helm's Trash view (the Recycle Bin on Windows) as the recovery route. On macOS it SHALL name the Finder Trash. Provider paths and internal proof terminology SHALL NOT be needed to understand the primary reason. The original action SHALL remain successful. No weaker identity proof SHALL be substituted to arm Undo.

#### Scenario: Unsupported rename remains successful
- **WHEN** a rename completes on a provider without guarded relocation support
- **THEN** the new name exists, Undo is unavailable with a concise explanation, and no older action is offered instead

#### Scenario: Windows trash points to the Trash view
- **WHEN** a Windows trash job completes without an exact receipt
- **THEN** Undo is unavailable, and its reason says to restore the item from Trash in Helm or from the Recycle Bin

### Requirement: Local undo identity is native and strong on Linux and Windows NTFS
The local provider SHALL claim strong mutation proofs, undo backups and guarded relocation only where the platform proves object identity from the file system itself: device and inode on Linux, and volume serial number plus file ID read from an open handle on Windows (ADR-0150). Proofs SHALL also cover content (or a directory's direct child names) and the platform change time, so a same-size edit or a replacement under the same name is detected. A Windows relocation token SHALL be the volume serial, file ID and creation time, which survive a same-volume rename and content edits but not a replacement. A Windows volume whose file system is not NTFS, a volume that reports no file ID, a file ID wider than 64 bits, a reparse-point ancestor or a path on another volume SHALL report the capabilities unavailable. Size and modification time alone SHALL NOT arm Undo. Any other result the provider cannot prove SHALL leave a short plain reason with no internal path or error text.

#### Scenario: Windows copy, new folder and rename are undoable
- **WHEN** Copy, Mkdir, New file, Rename, Move within one NTFS volume or Multi-rename completes on Windows and the user invokes global undo
- **THEN** the reverse job removes the created item or moves the entry back, guarded by its recorded proof or relocation token

#### Scenario: Unprovable result explains itself without internals
- **WHEN** a local result is published where no strong proof can be captured
- **THEN** Undo is unavailable with a short reason that contains no provider path and no proof terminology

### Requirement: Trash-view actions are undo barriers
A completed restore-from-trash, purge-from-trash or empty-trash job SHALL publish an unavailable undo descriptor, which acts as a barrier, with a short reason:
- after a restore: restored items can be sent to Trash again;
- after a purge or an empty: permanently deleted items cannot be recovered.

`file.undo` MUST NOT skip that descriptor to alter an older action. When a restore consumes a trash item that an older receipt names, that receipt SHALL resolve as missing or spent.

#### Scenario: Undo after a restore is refused honestly
- **WHEN** a restore from the Trash view completes and `file.undo` is invoked
- **THEN** a typed unavailable error with the restore reason is returned and no reverse job is submitted

#### Scenario: Restoring the receipt's item spends the receipt
- **WHEN** an item trashed by Helm with an exact receipt is restored from the Trash view, and an older undo entry for that trash is later invoked
- **THEN** undo refuses as missing or spent and changes nothing
