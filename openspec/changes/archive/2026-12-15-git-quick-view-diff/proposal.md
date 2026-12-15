## Why

After Git Changes shows which files changed, the next question is what changed. Today that needs an IDE or `git diff`. A partially staged file has two answers: what the next commit contains, and what is still only on disk.

## What Changes

- Quick View on a changed file in a Git worktree can show a diff instead of the file. Two choices: **staged** (`HEAD` to index) and **unstaged** (index to working tree). A file with both kinds of edits offers both.
- From Git Changes, `F3` on a row opens the same diff in the full diff view.
- A **file history** command lists commits that touched the selected file in bounded pages, following renames. From a commit, the user can view that version or diff it against its parent.
- **Blame** runs only on explicit request, for the visible line window, and is cancellable.

All of this is read-only.

## Capabilities

### New Capabilities

- `vcs-git-file-diff`: Staged and unstaged diffs, file history and on-demand blame for one file.

### Modified Capabilities

- `quick-view`: a diff preview mode for changed Git files.

## Impact

- `helm-vcs` gains blob, log and blame readers on the Git provider.
- `helm-core` reuses `DiffSession` and the viewer; Quick View gains a mode.
- `helm-api` additive commands, history page query and mode fields (snapshot update).
- Desktop, TUI and `helm-cli` surfaces; docs.

## Decision record

This change is recorded as ADR-0201 (docs/adr/0201-read-git-file-versions-into-capped-temp-files-for-the-diff-session.md).
