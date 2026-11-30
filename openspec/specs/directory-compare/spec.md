# directory-compare Specification

## Purpose
Compares the active and inactive pane listings in place (`Shift+F2`) by marking entries that are unique or strictly newer in each pane without performing extra disk reads.

## Requirements

### Requirement: Shift+F2 marks unique and newer entries in both panes
Helm SHALL expose `panel.compare_dirs` to compare the loaded entries of the left and right panes by basename. In each pane, Helm SHALL select regular files that are absent from the opposite pane or have a strictly newer known modification time than the matching file in the opposite pane. Entries with unknown timestamps on either side SHALL NOT be assumed newer. `..` SHALL never be selected. Comparison MUST NOT perform blocking filesystem reads or mutate files.

#### Scenario: Unique and newer files are marked in their respective panes
- **WHEN** the left pane has `only-left.txt`, `shared.txt` (mtime 200), and `same.txt` (mtime 100), and the right pane has `only-right.txt`, `shared.txt` (mtime 100), and `same.txt` (mtime 100), and `panel.compare_dirs` runs
- **THEN** the left pane selects `only-left.txt` and `shared.txt`, the right pane selects `only-right.txt`, and `same.txt` is unselected in both panes

#### Scenario: Missing timestamps are never falsely treated as newer
- **WHEN** `shared.txt` has a known mtime on the left and no mtime on the right, and `panel.compare_dirs` runs
- **THEN** `shared.txt` is not marked as newer in either pane
