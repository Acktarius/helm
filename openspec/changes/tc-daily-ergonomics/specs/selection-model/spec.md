## ADDED Requirements

### Requirement: All subdirectories in the active view can be sized in one bounded action
Helm SHALL expose `select.calculate_all_dir_sizes` to compute recursive byte totals for every uncomputed directory entry in the active tab's current view without altering selection marks. Already-computed directories SHALL be skipped. Walks MUST run asynchronously off the listing path, MUST NOT block cursor movement or window queries, and MUST cancel cleanly when the tab navigates away or rescans.

#### Scenario: Sizing all directories populates every subdirectory row
- **WHEN** the active directory contains two uncomputed subdirectories and `select.calculate_all_dir_sizes` completes
- **THEN** `query_window` reports `dir_size_computed = true` and the recursive byte total for both subdirectories while the selection set remains unchanged

#### Scenario: Navigation cancels an in-flight all-directory size walk
- **WHEN** `select.calculate_all_dir_sizes` is running and the tab navigates to another directory
- **THEN** the in-flight walk cancels without applying stale sizes to the new listing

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
