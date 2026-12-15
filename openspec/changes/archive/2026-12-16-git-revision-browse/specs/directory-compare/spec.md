## ADDED Requirements

### Requirement: Same-source entries compare by content identity

When both panes list entries from the same content-identity source, such as two revisions of one Git repository, Directory Compare SHALL compare matching regular files by content identity instead of modification time and SHALL mark differing files in both panes. When only one side has a content identity, Directory Compare SHALL mark only unique entries and report that a content comparison needs Directory Sync. Comparison SHALL remain free of file reads.

#### Scenario: Two revisions

- **WHEN** the left pane shows tag `v1`, the right pane shows tag `v2`, and `a.txt` changed between them while `b.txt` did not
- **THEN** `a.txt` is marked in both panes and `b.txt` in neither

#### Scenario: Revision against disk

- **WHEN** one pane shows a revision and the other a local folder
- **THEN** only entries unique to one side are marked and Helm reports that content comparison needs Directory Sync
