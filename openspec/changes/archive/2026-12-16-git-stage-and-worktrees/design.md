## Decisions

Run every index change through the Git executable so hooks, filters, line-ending settings and sparse checkout behave as the user expects. Stage with `git add -- <paths>`. Unstage with `git restore --staged -- <paths>`; in a repository without commits use `git rm --cached -- <paths>`. Paths go through argv in batches that fit the platform command-line limit, never through a shell.

Before staging, read the current scan. Files with both staged and unstaged edits are listed in a confirmation prompt explaining that their staged version will be replaced. Without confirmation nothing runs.

Index changes are not part of Helm's file undo. The prompt and result say so. After the action, request a refresh and show the rows from the new scan; Helm never assumes the result.

A Git error (index lock held, conflict state) is reported verbatim with the files it affected; Helm does not retry or delete lock files.

Worktrees come from `git worktree list --porcelain -z`. Opening a sibling resolves the relative folder against the other worktree; when absent, open its root and say so. Locked and prunable worktrees are shown with their state; a missing worktree path cannot be opened.

All commands are gated by the `[vcs] git` preference.
