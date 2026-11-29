## Purpose

Provides opt-in, debounced, cancellable local Git repository branch and file-status enrichment off the listing critical path.

## ADDED Requirements

### Requirement: Git status enrichment is local-only, debounced, and budget-capped
When `ui.git_status_enabled` is `true` or the `git` column set is active on a local directory inside a Git worktree, core SHALL run at most one debounced, cancellable repository-level status probe per worktree (never one probe per file) with a bounded execution deadline. Remote/archive mounts MUST NOT invoke Git probes. Results SHALL report the current branch/HEAD label and per-entry status badges (`modified`, `added`, `deleted`, `renamed`, `untracked`, `ignored`, `clean`) reconciled by `(enumeration_epoch, EntryId)`. If a probe exceeds its deadline, Helm SHALL abort cleanly and report a paused/timed-out indicator without degrading pane navigation.

#### Scenario: Local Git repo displays branch and modified status off the listing path
- **WHEN** `ui.git_status_enabled` is `true` and a local Git repository with one modified file `lib.rs` and one untracked file `tmp.txt` is opened
- **THEN** the listing displays immediately and background enrichment reports the branch name plus `modified` for `lib.rs` and `untracked` for `tmp.txt`

#### Scenario: Remote SFTP folder never invokes Git status probing
- **WHEN** `ui.git_status_enabled` is `true` and a pane opens an SFTP directory
- **THEN** zero Git probes are spawned
