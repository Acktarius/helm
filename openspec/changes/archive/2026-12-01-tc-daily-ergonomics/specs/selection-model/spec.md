## ADDED Requirements

### Requirement: Same-extension selection adds or removes matching files
Helm SHALL expose `select.same_extension` and `select.deselect_same_extension`. Using the active view's cursor entry, if the cursor is a regular file, `select.same_extension` SHALL add every regular file in the current view sharing the cursor's extension to the selection, and `select.deselect_same_extension` SHALL remove them. Matching SHALL use the same extension derivation as the listing `Ext` column and SHALL never select `..` or directories. Invoking either command when the cursor is `..` or a directory SHALL refuse with a typed error without mutating selection.

#### Scenario: Select same extension adds matching files to existing marks
- **WHEN** `notes.md` is already selected, the cursor is on `a.rs`, and `select.same_extension` runs in a view containing `a.rs`, `b.rs`, `dir.rs/` (directory), and `notes.md`
- **THEN** `a.rs`, `b.rs`, and `notes.md` are selected while `dir.rs/` remains unselected

#### Scenario: Deselect same extension removes only matching files
- **WHEN** `a.rs`, `b.rs`, and `notes.md` are selected, the cursor is on `a.rs`, and `select.deselect_same_extension` runs
- **THEN** `notes.md` remains selected and `a.rs` and `b.rs` are deselected

#### Scenario: Cursor on directory or parent row is refused
- **WHEN** the cursor is on `..` or a directory and `select.same_extension` runs
- **THEN** the command fails with a typed error and existing selection marks are unchanged
