## Decisions

Reuse the worktree scan from Git Changes (ADR-0162): one porcelain v2 scan per canonical worktree, shared by both panes and the changes view, with the same generation and coalescing rules. Porcelain lists only non-clean paths, so per-entry markers are lookups in that map and folder rollups are prefix counts over it. No per-file Git process and no tree walk.

Never request `--ignored` for the whole worktree. Ignored state comes from one `git check-ignore --stdin -z` batch for the entries in the visible window, cached per directory and generation.

Window queries carry an optional marker per row and a pane-level state. Clients receive only the rows they asked for. A completed scan emits an invalidation event with the worktree identity and generation; clients re-query their windows.

Folder watches are not recursive. A watch event in the visible folder, a change to `.git/HEAD` or `.git/index` (debounced), focus return and manual refresh request a new scan. The header shows when markers may be stale.

Remote and archive panes never start Git. Non-repository folders cost one cached discovery result per directory.

A marker shows both index and worktree state when both are set, matching Git Changes.
