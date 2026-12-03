# 0162. Run optional Git scans in the workspace

- **Status**: Accepted
- **Date**: 2026-12-03
- **Area**: Workspace, version control and frontends

## Context

A normal directory listing cannot represent a deleted file. A single status marker also loses information when a file has both staged and unstaged edits. Developers need a worktree-wide view, and users decide which version-control tools Helm may run.

## Decision

Give each version-control provider its own persisted preference. Check the preference in the workspace before dispatching provider work. Disabling Git cancels its workers and invalidates their results. Git currently defaults to off.

Run the installed Git executable directly on a background worker in `helm-vcs`. Parse NUL-delimited porcelain v2 status and keep both status columns and native filenames. Share scans by canonical worktree and retain each view's originating pane and visible path for navigation. Frontends request pages and identify the selected row by its displayed generation and index.

## Alternatives considered

Embedding a Git library would introduce another implementation of repository discovery and status semantics. A shared Git/SVN status interface would commit Helm to a common model before the SVN integration establishes which operations it needs.

## Consequences

The CLI, desktop and TUI can use the same scan and navigation rules. Ordinary file listings remain available when Git is missing. Refresh incurs process startup and worktree scanning costs. Future providers need their own preference and execution checks.

## References

[Git Changes specification](../../openspec/specs/vcs-git-changes/spec.md) and [archived change](../../openspec/changes/archive/2026-12-03-vcs-git-changes/proposal.md).
