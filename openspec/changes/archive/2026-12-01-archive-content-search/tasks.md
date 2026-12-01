## 1. Core archive search engine

- [x] 1.1 Add `search_archives`, `max_archive_depth`, and archive coverage counters to `FindCriteria`, `FindCoverage`, and `helm-api`, updating snapshots; verify `cargo test -p helm-api`.
- [x] 1.2 Implement bounded archive member traversal and chunked member content search inside `FindSession` with nesting-depth/byte caps, cancellation, and zero-read fast path when `search_archives = false`; verify with `FakeVfs` and hostile/corrupt/encrypted zip/tar/7z fixtures in `cargo test -p helm-core find`.
- [x] 1.3 Wire on-demand archive mounting in `find.jump` and `FindResults` operations (view/copy from fed archive hits); verify with `cargo test -p helm-core`.

## 2. CLI, Desktop, TUI, and docs

- [x] 2.1 Add `helm-cli find --search-archives` and `--max-archive-depth` with JSON coverage output and end-to-end integration tests in `cargo test -p helm-cli`.
- [x] 2.2 Regenerate desktop API types and add "Search archives" checkbox and archive coverage notices to desktop Find dialog; verify Vitest tests, contrast gate, and `vite build`.
- [x] 2.3 Add "Search archives" toggle and coverage line to TUI Find screen; verify `cargo test -p helm-tui`.
- [x] 2.4 Update `docs/user-guide.md` and `docs/tc-migration.md`; verify workspace clippy, `cargo fmt --check`, and non-soak workspace tests pass.
