## MODIFIED Requirements

### Requirement: Undo is one global single-step action
Helm SHALL maintain a bounded workspace-global LIFO undo stack (capped by `ops.undo_max_steps` and `ops.undo_backup_max_mb`) ordered by submission sequence of completed mutating jobs, plus a companion workspace-global redo stack. Both stacks MUST NOT depend on the active pane, cursor, tab, or frontend. Neither undo nor redo SHALL be available while any mutating job is active, parked, paused, or recovered.

#### Scenario: Focus changes do not change undo ownership
- **WHEN** a copy from the left pane to the right pane completes, followed by a rename, and focus moves to either pane
- **THEN** global undo targets the rename first, and after that undo completes, targets the copy second

#### Scenario: Concurrent jobs use submission order
- **WHEN** two mutating jobs were submitted in order and both have reached terminal states
- **THEN** the later-submitted job sits above the earlier-submitted job on the undo stack regardless of completion timing

### Requirement: Irreversible actions are explicit undo barriers
Permanent delete and every other irreversible action SHALL push an explicit unavailable barrier onto the top of the undo stack naming a concise reason. Provider-delete fallback from trash, external-editor changes, and any effect without a complete safe inverse SHALL push an unavailable barrier. `file.undo` MUST NOT skip past a barrier to alter an older entry beneath it.

#### Scenario: Permanent delete cannot be undone
- **WHEN** a reversible copy completes, then `file.delete_permanent` completes, and the user invokes `file.undo`
- **THEN** Helm returns a typed unavailable error stating that permanent delete cannot be undone, submits no reverse job, and does not touch the older copy

#### Scenario: Unsupported trash restore is honest
- **WHEN** trash succeeds but its backend cannot return an exact restore receipt
- **THEN** the top of the undo stack reports that in-app undo is unavailable while preserving the original trash success

### Requirement: Undo runs once as a journaled reverse job
`file.undo` SHALL durably pop the top ready undo entry and submit one reverse job through the ordinary operation engine. The reverse job SHALL use ordinary progress, checkpoint, error, event, crash-recovery, and listing-invalidation contracts. Upon clean completion with a provable forward inverse, the engine SHALL push a redo entry onto the global redo stack; if the reverse cannot be safely redone, redo SHALL report an honest unavailable reason. Any new ordinary mutating job SHALL clear the redo stack and reclaim redo-only backups.

#### Scenario: One command submits one reverse job
- **WHEN** `mkdir A` completes, then `copy f into A` completes, and `file.undo` runs twice
- **THEN** the first `file.undo` submits one reverse job removing `A/f` and the second `file.undo` submits one reverse job removing `A`

#### Scenario: Restart recovers an interrupted inverse
- **WHEN** the process stops after some inverse items checkpoint and the queue reopens
- **THEN** completed inverse items are not repeated and the remaining inverse work stays recovered until explicit resume

## ADDED Requirements

### Requirement: Redo reverses the most recently undone step safely
Helm SHALL expose `file.redo` to durably pop the top ready entry from the global redo stack and submit one journaled forward job through the operation engine, enforcing the exact same proof, staleness, and collision checks as `file.undo`. Upon clean completion, the redone action SHALL return to the top of the undo stack. Submitting any new ordinary mutating job SHALL clear the redo stack.

#### Scenario: Undo followed by redo restores the operation
- **WHEN** a local rename `a.txt -> b.txt` completes, `file.undo` restores `a.txt`, and `file.redo` runs
- **THEN** `a.txt` is renamed back to `b.txt` and `file.undo` can undo it again

#### Scenario: New mutation clears redo history
- **WHEN** a rename is undone (arming redo) and then `file.mkdir` completes
- **THEN** the redo stack is empty and `file.redo` refuses with a typed unavailable error

### Requirement: Undo stack enforces step count and backup byte budgets
Helm SHALL enforce `ops.undo_max_steps` and `ops.undo_backup_max_mb` by evicting the oldest entries from the bottom of the undo stack and reclaiming their journal-owned backup files atomically. If a single job's overwrite backup exceeds `ops.undo_backup_max_mb`, the job SHALL still succeed and push a concise size-limit undo barrier rather than failing the operation or exceeding disk budgets.

#### Scenario: Oldest undo entries evict cleanly when step cap is exceeded
- **WHEN** `ops.undo_max_steps = 2` and three reversible `mkdir` jobs complete in order
- **THEN** the undo stack retains the latest two `mkdir` jobs and the oldest entry is evicted cleanly
