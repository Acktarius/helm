## 1. Journal and engine multi-step stack (`helm-ops`)

- [x] 1.1 Extend the durable operation journal to store bounded LIFO Undo and Redo stacks with seamless v1 single-slot migration and atomic eviction/orphan backup sweep; verify `cargo test -p helm-ops` including crash-recovery tests.
- [x] 1.2 Implement `file.redo` forward-job planning/execution with identical proof, staleness, collision, barrier, and backup-cap enforcement; verify with `FakeVfs` and local NTFS/Linux proof tests in `cargo test -p helm-ops`.

## 2. Core, settings, keymap, and API

- [x] 2.1 Add `ops.undo_max_steps` and `ops.undo_backup_max_mb` to `helm-core` settings, register `file.redo`, bind `Ctrl+Y` and `Ctrl+Shift+Z` in `default.toml`, extend `UndoStatusSnapshot`, and update registry/keymap/API snapshots; verify `cargo test -p helm-api` and `cargo test -p helm-core`.

## 3. CLI, Desktop, TUI, and docs

- [ ] 3.1 Add `helm-cli redo` and `helm-cli undo --list` with headless product-loop tests covering multi-step undo, redo, new-mutation redo clear, and permanent-delete barrier in `cargo test -p helm-cli`.
- [ ] 3.2 Regenerate desktop API types and add Redo button, Undo/Redo stack summary tooltip/popover, and Settings → Operations retention controls in `apps/helm-desktop`; verify Vitest tests, contrast gate, and `vite build`.
- [ ] 3.3 Wire `file.redo` and stack count indicator in `apps/helm-tui`; verify `cargo test -p helm-tui`.
- [ ] 3.4 Update `docs/user-guide.md`, `docs/tc-migration.md`, and `docs/roadmap.md` (R1), draft ADR amending ADR-0084 on archive, and verify workspace clippy, `cargo fmt --check`, and non-soak workspace tests pass.
