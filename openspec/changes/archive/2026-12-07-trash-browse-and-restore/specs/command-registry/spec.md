## ADDED Requirements

### Requirement: Trash browsing commands are registered without new global chords
The command registry SHALL contain `trash.open`, `trash.restore`, `trash.restore_to`, `trash.purge` and `trash.empty`, each with a validated argument schema and a plain title. The titles of `trash.purge` and `trash.empty` SHALL state that the deletion is permanent. The title of `trash.restore` SHALL NOT imply overwriting. None of these commands SHALL gain a default key binding. They SHALL be discoverable in the palette, and the Trash route's key meanings SHALL come from core route dispatch rather than from keymap data.

#### Scenario: Trash commands are discoverable
- **WHEN** the registry is searched for "trash" or "restore"
- **THEN** all five `trash.*` commands are offered, and the purge and empty titles say "permanently"

#### Scenario: Default keymap is unchanged
- **WHEN** the default keymap snapshot is compared after this change
- **THEN** it is identical, and `F8` and `Delete` still name `file.trash`
