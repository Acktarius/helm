## ADDED Requirements

### Requirement: Favorites show recorded health without probing
The picker and the manager SHALL present each favorite's recorded health from the shared observation. When the latest outcome was a failure, they SHALL show its cause and day, for example "Couldn't open · Folder not found · 2 days ago". Otherwise they SHALL show "Opened today" or the relative last-success day, and nothing when no outcome is recorded. Health SHALL be worded as a past observation, never as a live status. It SHALL NOT rely on color alone, and it SHALL be included in each row's accessible description. The manager SHALL also show the identity status: "Follows renames and moves on this volume", or the unsupported reason, or that it will be recorded on the next successful open, or that it does not apply to remote favorites. Opening the picker or the manager SHALL NOT trigger identity, file-system or network calls.

#### Scenario: Failed favorite shows its recorded cause
- **WHEN** the picker opens and a favorite's latest recorded outcome is a not-found failure from yesterday
- **THEN** its row states that it could not be opened yesterday because the folder was not found, and no file-system call was made

#### Scenario: Unsupported volume is explained in the manager
- **WHEN** the manager shows a favorite on a FAT-family volume
- **THEN** the favorite's details state that it cannot follow renames or moves on that file system

### Requirement: Relocation is confirmed in the picker after an explicit open
When an explicit open returns a relocation offer, the picker SHALL keep its query. When the open came from outside the picker, such as an assigned binding, the desktop SHALL open the picker for the captured pane with that favorite selected. The picker SHALL show "Moved to <full candidate path> — update favorite?" with Update and open as the primary action, plus Open once and Cancel, and it SHALL keep the existing Edit path and Remove favorite repair actions available. Each action SHALL be reachable by keyboard and pointer. Escape SHALL cancel without changes and return focus to the originating row. After Update and open succeeds, the desktop SHALL show persisted feedback with Undo. Stale-offer, conflict, in-trash, ambiguous, not-found (with any limited coverage), volume and timeout outcomes SHALL each show their own message, and none of them SHALL offer an update.

#### Scenario: Keyboard relocation
- **WHEN** the user presses Enter on a favorite whose folder was renamed and then activates Update and open
- **THEN** the captured target shows the renamed folder, the favorite's path is updated, and Undo is offered

#### Scenario: Escape declines relocation
- **WHEN** the relocation prompt is showing and the user presses Escape
- **THEN** the prompt closes, the favorite and panes are unchanged, and focus returns to the favorite's row

#### Scenario: Trash result offers no update
- **WHEN** an explicit open finds the favorite's folder in the Recycle Bin
- **THEN** the picker says that the folder is in the Recycle Bin and offers no Update action
