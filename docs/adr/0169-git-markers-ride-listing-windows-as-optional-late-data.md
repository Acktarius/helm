# 0169. Git markers ride listing windows as optional, late data

- **Status**: Accepted
- **Date**: 2026-12-04
- **Area**: Workspace, frontend API, version control
- **Related**: [ADR-0162](0162-run-optional-git-scans-in-the-workspace.md), ADR-0004 and ADR-0010 (events stay invalidation-shaped), [archived change](../../openspec/changes/archive/2026-12-04-git-status-badges/proposal.md)

## Context

While browsing folders, developers want to see which visible files and folders have Git changes. Listing is the hottest path in Helm (P1). Git can be slow on large worktrees, missing, or disabled. Ignored folders can hold millions of files.

## Decision

Attach Git data to the existing listing window as an optional block: `WindowResult.git` holds a pane-level scan state (`pending`, `current`, `refreshing`, `stale`, `unavailable`), branch or detached commit, ahead/behind, and one marker per returned row. `ListWindow` never waits for Git. The first window says `pending` and marks no row. When a scan or an ignore batch lands, core emits `Event::GitMarkersChanged { tab, generation }`, and clients query the window again. The event carries no data.

Markers are lookups in an index built once per worktree scan. The worktree scan is the one Git Changes already runs (ADR-0162). Folder rollups are prefix counts. Ignored state comes only from one `git check-ignore --stdin -z` batch for the visible names, cached per directory and scan generation. Helm never asks Git for every ignored file.

Rescans start from the visible folder's watch, a debounced watch on `.git/HEAD` and `.git/index`, `Command::AppFocused`, and refresh. A failed refresh after a success keeps the previous markers and reports `stale`. Remote and archive panes never start Git. Dimming ignored names is a separate setting, `vcs.git_dim_ignored`, that only works while `vcs.git` is on.

## Alternatives considered

- **Push markers in the event.** Rejected: it breaks ADR-0004, and each client would have to merge data into windows it may not hold.
- **A separate marker query per pane.** Rejected: frontends would align two requests by row and could show markers for an old listing.
- **`git status --ignored` for the worktree.** Rejected: the cost grows with the ignored file count, for example `node_modules` or build output.
- **Per-file Git calls or a tree walk for rollups.** Rejected: one process per row, against the listing budget.

## Consequences

**Positive:** listing speed does not depend on Git. The held-status product loop and the `git-first-window`/`git-enumerate` bench metrics use the 150 ms enumerate budget. Every frontend gets markers from the same window query.

**Negative:** a marker can trail a change outside Helm until a watch, focus, or refresh triggers a rescan. The header says when markers may be stale. Each window query takes the marker lock.

**Neutral:** `helm-cli ls` prints a header line and a marker column only when Git is on inside a worktree. Otherwise its output is unchanged. `helm-cli workspace wait-git-markers` lets scripts wait for the event.

## References

[Capability spec](../../openspec/specs/vcs-git-status-badges/spec.md), [design](../../openspec/changes/archive/2026-12-04-git-status-badges/design.md), `docs/benchmarks.md` (Git listing metrics).
