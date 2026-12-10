# 0189. Publish local SVN status in pane windows

- **Status**: Accepted
- **Date**: 2026-12-10
- **Area**: Workspace, listing API and frontends
- **Related**: [Git scan ownership](0162-run-optional-git-scans-in-the-workspace.md), [SVN client and server checks](0167-run-svn-through-the-installed-client-with-an-explicit-server-check.md), [archived proposal](../../openspec/changes/archive/2026-12-10-vcs-pane-status-badges/proposal.md)

## Context

A file pane can move to another directory or page before a status scan completes. SVN tracks directories and properties directly. Its content and property changes need to survive the trip from the client to each frontend.

## Decision

Use the existing background pane worker to discover the nearest enabled repository. Git takes precedence when both roots coincide. Cache an offline SVN status index by working-copy root and publish an optional `svn` field in `ListWindow`. Its markers align with the requested rows and retain content, property and tree-conflict state. A directory's own status takes precedence over its descendant count.

The desktop and terminal use the same symbols and color meanings. The Changes dialog retains its explicit server check.

## Alternatives considered

Querying SVN for each visible file would make process launches grow with the window size. Translating SVN properties into Git index or worktree fields would give users incorrect explanations for property edits.

## Consequences

CLI clients can read the same pane data as the frontends. Scrolling reuses the working-copy index, and the pane can paint names while discovery runs. The pane scan includes ignored entries and stops at external working-copy boundaries. When a user opens an external, the pane discovers its root separately. Opening the Changes dialog can start a separate local scan because its coverage differs.

## References

[SVN changes specification](../../openspec/specs/vcs-svn-changes/spec.md) and [Git status badges specification](../../openspec/specs/vcs-git-status-badges/spec.md).
