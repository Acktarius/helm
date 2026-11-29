## 1. Core enrichment, thumbnails, and Git probe

- [ ] 1.1 Add `PaneViewMode`, `ColumnSetId`, grid-column cursor navigation, and UI enrichment settings to `helm-core` and `helm-api`, bind `Ctrl+Shift+F1` in `default.toml`, and update snapshots; verify `cargo test -p helm-api` and `cargo test -p helm-core`.
- [ ] 1.2 Implement bounded async thumbnail decode worker with dimension/memory safety caps, cancellation on navigation/scroll, and disk-capped LRU cache; verify with `FakeVfs` and corrupt/oversized image fixtures in `cargo test -p helm-core`.
- [ ] 1.3 Implement lazy visible-window enrichment scheduler for `media` (dimensions/date) and `permissions` column sets plus work-counting regression tests asserting zero enrichment reads occur during initial listing; verify `cargo test -p helm-core`.
- [ ] 1.4 Implement opt-in, local-only, debounced, deadline-capped Git status probe (`git-status-enrichment`) with cancellation and epoch reconciliation; verify unit tests cover modified/untracked/clean states, deadline abort, and zero probing on remote mounts.

## 2. CLI, Desktop, TUI, and docs

- [ ] 2.1 Add `helm-cli` workspace commands for `view.thumbnails_toggle`, `view.column_set`, and enrichment queries with integration tests in `cargo test -p helm-cli`.
- [ ] 2.2 Regenerate desktop API types and implement virtualized Thumbnail grid view, column-set selector, lazy metadata cells, Git branch/status badges, and Settings controls; verify Vitest tests, contrast gate, row-motion gate (ADR-0050), and `vite build`.
- [ ] 2.3 Implement column-set switching and Git status column/branch indicator in `apps/helm-tui`; verify `cargo test -p helm-tui`.
- [ ] 2.4 Run large-directory navigation benchmarks (`helm-cli bench --check`) verifying zero listing/navigation regression, and update `docs/tc-migration.md`, `docs/user-guide.md`, and `docs/roadmap.md` (R4, R9, R15); verify workspace clippy and `cargo fmt --check`.
