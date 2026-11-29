## ADDED Requirements

### Requirement: Alt+F9 binds unpack and Alt+Shift+F9 binds test archive
The default keymap SHALL bind `Alt+F9` to `file.unpack` and `Alt+Shift+F9` to `file.archive_test`, matching Total Commander archive chords, and both bindings SHALL be snapshot-guarded.

#### Scenario: Archive chords resolve in default keymap
- **WHEN** `Alt+F9` and `Alt+Shift+F9` are resolved against the default keymap
- **THEN** they yield `file.unpack` and `file.archive_test` respectively
