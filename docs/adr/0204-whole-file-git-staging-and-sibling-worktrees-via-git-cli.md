# 0204. Whole-file Git staging and sibling worktrees via the Git CLI

- **Status**: Accepted
- **Date**: 2026-12-16
- **Area**: `helm-vcs`, `helm-core`, `helm-api`, `helm-cli`, `helm-desktop`, `helm-tui`
- **Related**: `openspec/changes/archive/2026-12-16-git-stage-and-worktrees/`, ADR-0201, ADR-0203

## Context

Developers reviewing Git changes or comparing parallel checkouts in Helm had to leave the file manager to stage/unstage marked files or to open the same relative folder in a sibling worktree. Introducing index mutations and worktree navigation creates cross-layer contracts around shell safety, index-lock handling, Helm's file-undo boundary, and how worktree entries interact with location-based policies (capacity bars, network listing deadlines, and folder-tree root ownership).

## Decision

1. **Whole-file index mutations run through the Git CLI with argv batching and explicit overwrite confirmation.**
   - `git.stage` executes `git --literal-pathspecs add -- <paths>` and `git.unstage` executes `git --literal-pathspecs restore --staged -- <paths>` (or `git --literal-pathspecs rm --cached -f -- <paths>` on an unborn `HEAD`, touching only the index), never via a shell, batched within a 16 KiB argv budget.
   - Before staging any file that currently has both staged and unstaged edits, core parks a `GitStageConfirmationPrompt` naming those files, explaining that staging replaces the staged version, and stating that Git index changes are not part of Helm's file undo. Declining runs no Git command and leaves the index untouched; confirming re-scans before mutating.
   - Helm never retries or removes `.git/index.lock`; Git stderr is surfaced verbatim alongside affected and already-completed files, and any partial completion triggers a post-action rescan. All index outcomes explicitly carry the non-undoable notice. Discard, commit, hunk staging, and network Git commands remain out of scope.
2. **Sibling worktrees are read via `git worktree list --porcelain -z` and exposed as `LocationKind::GitWorktree` without overriding underlying volume semantics.**
   - `git.open_worktree` opens the active pane's relative folder in the opposite pane by default (falling back visibly to the worktree root when absent), refuses missing and bare worktrees, and never switches branches.
   - Active repository worktrees are projected into the location picker as `LocationKind::GitWorktree`, but excluded from drive-capacity identity (`provider_identity`), listing-budget classification (`listing_deadline`), and folder-tree mount resolution (`tree_follow`) so repositories on network shares retain Network budgets and share roots.
3. **Gating and keymap discipline.**
   - Every staging and worktree entry point is gated by `[vcs] git`. `git.stage`, `git.unstage`, and `git.open_worktree` ship with `default_binding: None` until global keybindings are explicitly reviewed.

## Alternatives considered

- **Linking `libgit2` / `gitoxide` for index writes** — rejected to stay aligned with ADR-0201/0203, match user Git config/hooks/worktree extensions identically, and avoid index-format divergence.
- **Treating Git index changes as part of Helm's file undo stack** — rejected because index operations interact with external Git state and would silently conflict with commits, resets, or external Git clients.
- **Classifying worktree locations as `LocationKind::Local`** — rejected because worktrees under a mapped network drive or UNC share would silently steal longest-prefix lookups from the underlying `Network` location.

## Consequences

### Positive
- Safe, shell-free, cross-platform whole-file staging and worktree navigation with zero new native Git library dependencies.
- Clear user boundary between Helm file undo and Git index operations.
- Network-hosted Git repositories keep Network timeouts and folder-tree roots even when worktree picker entries are cached.

### Negative
- Staging/unstaging and worktree listing require an installed `git` binary on `PATH` and `[vcs] git = true`.
- Read-only worktree cache lookups match normalized paths without extra disk canonicalization, so non-canonical Windows spellings miss the cache until refreshed.

### Neutral
- Default global keybindings for `git.open_worktree` (and optionally staging commands) are deferred to a dedicated post-review keymap proposal.

## References

- Archive: `openspec/changes/archive/2026-12-16-git-stage-and-worktrees/`
- Specs: `openspec/specs/vcs-git-staging/spec.md`, `openspec/specs/vcs-git-worktrees/spec.md`
