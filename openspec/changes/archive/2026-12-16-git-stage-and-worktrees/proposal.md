## Why

After reviewing changes in Helm, a developer has to switch to a terminal or Git client just to stage the files they selected. Developers using several worktrees also want to look at the same folder in another checkout side by side.

## What Changes

- **Stage** and **unstage** marked whole files from Git Changes or an ordinary pane. After the action, Helm rescans and shows the resulting state.
- Staging a file that already has staged edits and further unstaged edits replaces its staged version. Helm names those files and asks for confirmation before doing it.
- **Open sibling worktree**: pick another worktree of the same repository and open the same relative folder in the opposite pane, falling back visibly to its root.
- Worktrees of the current repository appear in the location picker.

No discard, commit, hunk staging or network operations.

## Capabilities

### New Capabilities

- `vcs-git-staging`: Whole-file stage and unstage with confirmation for overwriting staged edits.
- `vcs-git-worktrees`: Listing worktrees and opening a sibling worktree in the opposite pane.

## Impact

- `helm-vcs` gains index mutations and worktree listing through the Git executable.
- `helm-core` commands, confirmation flow and location entries; `helm-api` additive commands and prompt (snapshot update).
- Keymap entries only after the commands exist in the registry; desktop, TUI and `helm-cli`.

## Decision record

This change is recorded as ADR-0204 (`docs/adr/0204-whole-file-git-staging-and-sibling-worktrees-via-git-cli.md`).
