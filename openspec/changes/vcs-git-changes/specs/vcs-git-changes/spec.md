## ADDED Requirements

### Requirement: Inspect Git worktree changes

Helm SHALL expose worktree-wide changes from a nested local folder in a separate read-only view with branch and scan state.

#### Scenario: Mixed changes

- **WHEN** a user opens the changes view in a worktree
- **THEN** the view shows paged records with separate staged and unstaged markers, untracked, deleted and conflicted files, and both paths of a rename.

#### Scenario: Refresh and page

- **WHEN** a user requests another page or manually refreshes
- **THEN** paging reads the current result and refresh starts a new scan whose result cannot be overwritten by an older scan.

#### Scenario: Missing Git

- **WHEN** Git cannot run
- **THEN** the view reports unavailable and directory listing remains usable.

#### Scenario: Jump

- **WHEN** a user jumps to a changed file that still exists
- **THEN** Helm reveals it in the owning pane and preserves the other pane.
