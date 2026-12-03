## 1. Staging

- [ ] 1.1 Test and implement stage and unstage with a fake runner: batching, unborn HEAD, conflicts, index lock errors.
- [ ] 1.2 Implement the confirmation for files with both staged and unstaged edits and the post-action rescan.

## 2. Worktrees

- [ ] 2.1 Test and implement worktree listing (main, linked, locked, prunable, missing) and opening the same relative folder with root fallback.
- [ ] 2.2 Add worktrees to the location picker.

## 3. API and frontends

- [ ] 3.1 Add commands and prompt to the registry and API; update snapshots.
- [ ] 3.2 Wire desktop, TUI and `helm-cli`; propose key bindings in the keymap only after review.

## 4. Product loop

- [ ] 4.1 In a temp repo, mark two modified files and stage them through `helm-cli workspace`; assert `git status` shows them staged. Edit, stage and edit a third file, stage it again, and assert the confirmation appears and declining leaves the index unchanged. Unstage one file and assert the result. Add a linked worktree, open it from a nested folder, and assert the opposite pane shows the same relative folder; remove that folder in the worktree and assert the root fallback is reported.
- [ ] 4.2 Update running-helm and the user guide.
