## Why

Media-heavy and developer Total Commander users rely on three pane-presentation views that Helm does not yet provide (`docs/roadmap.md` R15, R9, R4): **Thumbnails view** (`Ctrl+Shift+F1`) for browsing photo/asset folders visually without opening Quick View row by row, **Custom Column Sets** (built-in metadata profiles like Media dimensions/date or Permissions/Owner), and an opt-in **Git Status** column & branch indicator for local repositories — all strictly bounded and asynchronous so Helm's signature large-directory speed never regresses.

## What Changes

- **Thumbnail Grid View (`Ctrl+Shift+F1`, `view.thumbnails_toggle`):**
  - Toggle active tab display mode between `Details` (default) and `Thumbnails` (with configurable thumbnail size preset `small` / `medium` / `large`).
  - Backed by a core-owned, bounded, cancellable async thumbnail decode worker and LRU memory + disk cache (keyed by path + size + mtime + target dimensions) strictly for the currently visible window, completely off the directory listing critical path (P1 / ADR-0096).
  - Keyboard grid navigation (`Left`/`Right`/`Up`/`Down` mapped over visible grid columns), selection (`Insert`, `Space`, `Shift+Arrows`), `F3`/`F4`/`F5`/`F6`/`F8`, and `..` remain core-authoritative.
- **Custom Column Sets (`view.column_set`):**
  - Named built-in column profiles selectable per tab (and optionally saved in favorite view presets): `Default` (`Name`, `Ext`, `Size`, `Modified`), `Media` (`Name`, `Ext`, `Dimensions`, `Taken`, `Size`), `Details+Permissions` (`Name`, `Ext`, `Size`, `Modified`, `Attributes/Mode`), and `Git` (`Name`, `Ext`, `Git`, `Size`, `Modified`).
  - Extra metadata cells resolve lazily ONLY for visible window rows via a bounded enrichment queue (ADR-0096 pattern), never blocking initial folder reveal or listing sort on uncached metadata.
- **Opt-in Lazy Git Status Enrichment (`git-status-enrichment`):**
  - When enabled (`ui.git_status_enabled` or when the `Git` column set is active on a local directory inside a Git worktree), core runs a single debounced, cancellable background Git status probe per repository root (never spawning one process per file!), publishing branch name + compact per-entry status badges (`M`, `A`, `D`, `?`, `R`, `!`, clean) off the listing path.

## Capabilities

### New Capabilities

- `thumbnail-view`: Bounded, cancellable, cached async thumbnail generation and grid-view navigation (`Ctrl+Shift+F1`) over visible pane windows.
- `custom-columns`: Named built-in column sets with lazy visible-window metadata enrichment off the listing critical path.

### Modified Capabilities

- `file-panel`: render `Thumbnails` grid mode, active custom column set headers/cells, and optional Git branch/status badges while preserving P1 navigation budgets.
- `keymap`: bind `Ctrl+Shift+F1` to `view.thumbnails_toggle`.
- `settings-store`: add `ui.thumbnail_size`, `ui.thumbnail_cache_max_mb` and `ui.default_column_set`.
- `frontend-api`: additive `PaneViewMode`, `ColumnSetId`, `WindowResult.columns` / `WindowResult.thumbnails`, `Query::Thumbnail` and `Event::EnrichmentChanged`.

As built, the Git set reuses the existing `vcs.git` scan (`vcs-git-status-badges`) and the thumbnail cache is memory-only; see `design.md` § Deviations.

## Impact

- `crates/helm-core`: bounded async thumbnail worker & cache manager, column-set registry & lazy enrichment scheduler, debounced Git status worker (evaluating `gix` vs single-call `git status --porcelain=v2` per repo in design/ADR), `default.toml` binding, snapshots.
- `crates/helm-api`: additive pane view mode, column-set, thumbnail, and Git enrichment query/event types; snapshots.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: CLI view-mode/column-set/enrichment queries, Desktop thumbnail grid + column-set picker + Git badges (row-motion gated), TUI column-set support & Git column.
- Docs: update `docs/tc-migration.md`, `docs/user-guide.md`, and `docs/roadmap.md` (R4, R9, R15).

## Decision record

[ADR-0211](../../../../docs/adr/0211-lazy-visible-window-enrichment-for-thumbnails-and-column-sets.md) records lazy visible-window enrichment for thumbnails and column sets.
