## 1. Core enrichment and thumbnails

- [x] 1.1 Add `PaneViewMode`, `ColumnSetId`, grid-column cursor navigation, and UI enrichment settings to `helm-core` and `helm-api`, bind `Ctrl+Shift+F1` in `default.toml`, and update snapshots; verify `cargo test -p helm-api` and `cargo test -p helm-core`.
- [x] 1.2 Implement bounded async thumbnail decode worker with dimension/memory safety caps, cancellation on navigation/scroll, and a capped cache; verify with `FakeVfs` and corrupt/oversized image fixtures in `cargo test -p helm-core`. (As built: memory-only cache bounded by `ui.thumbnail_cache_max_mb`; see design.md § Deviations.)
- [x] 1.3 Implement lazy visible-window enrichment scheduler for `media` (dimensions/date) and `permissions` column sets plus work-counting regression tests asserting zero enrichment reads occur during initial listing; verify `cargo test -p helm-core`.
- [x] 1.4 ~~Implement opt-in Git status probe (`git-status-enrichment`)~~ Not built: the shipped opt-in `vcs.git` scan (`vcs-git-status-badges`) already provides local-only, cancellable branch and status markers; the `git` column set reuses it. Capability dropped from this change.

## 2. CLI, Desktop, TUI, and docs

- [x] 2.1 Add `helm-cli` coverage for `view.thumbnails_toggle`, `view.column_set`, `view.grid_columns` and the thumbnail query (`query window`, `query-api {"Thumbnail":…}`, `wait-enrichment <pane>`) with integration tests in `cargo test -p helm-cli`.
- [x] 2.2 Regenerate desktop API types and implement the virtualized Thumbnail grid, lazy column-set cells and Settings controls; verify Vitest tests, contrast gate, row-motion gate (ADR-0050), and `vite build`. (Column-set selection is the palette's **Choose Column Set** plus the Settings default; no per-pane dropdown. Git badges are the existing `vcs.git` column.)
- [x] 2.3 Implement column-set switching and the column-set cell in `apps/helm-tui` (Git status column and branch summary already exist); verify `cargo test -p helm-tui`.
- [x] 2.4 Update `docs/tc-migration.md`, `docs/user-guide.md`, `docs/roadmap.md` (R4, R9, R15), settings docs and ADR-0211; verify workspace clippy and `cargo fmt --check`. Benchmarks: see verification notes below.

## Verification notes

- Product loop (P2): `apps/helm-cli/tests/thumbnails_and_columns.rs` drives `helm-cli workspace` over real local files: Media cells go from pending to dimensions, thumbnails decode to PNG (and a corrupt PNG becomes unavailable), and the grid cursor steps by the reported width.
- Desktop UI e2e (Playwright against Tauri): notApplicable for this change; presentation is covered by Vitest DOM tests (`panel/thumbnailGrid.dom.test.ts`) over the real `FilePanel`, and logic by core and CLI tests.
