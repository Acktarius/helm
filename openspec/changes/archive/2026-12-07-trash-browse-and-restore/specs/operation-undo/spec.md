## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: Unsupported inverse operations explain recovery concisely
A completed rename or trash action without safe inverse support SHALL replace Undo with an unavailable barrier and a short actionable reason. On Windows and Linux, trash without an exact receipt SHALL name Helm's Trash view (the Recycle Bin on Windows) as the recovery route. On macOS it SHALL name the Finder Trash. Provider paths and internal proof terminology SHALL NOT be needed to understand the primary reason. The original action SHALL remain successful. No weaker identity proof SHALL be substituted to arm Undo.

#### Scenario: Unsupported rename remains successful
- **WHEN** a rename completes on a provider without guarded relocation support
- **THEN** the new name exists, Undo is unavailable with a concise explanation, and no older action is offered instead

#### Scenario: Windows trash points to the Trash view
- **WHEN** a Windows trash job completes without an exact receipt
- **THEN** Undo is unavailable, and its reason says to restore the item from Trash in Helm or from the Recycle Bin
