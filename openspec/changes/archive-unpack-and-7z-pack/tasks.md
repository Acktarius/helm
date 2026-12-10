## 1. Archive VFS and 7z writer

- [x] 1.1 Evaluate and add/enable `.7z` write support in `helm-vfs` (recording dependency justification against `docs/tech-stack.md`) and add streaming integrity-check helpers for zip/tar/tar.gz/7z; verify with `cargo test -p helm-vfs` covering round-trip `.7z` pack/list/read and corrupted-member detection.
- [x] 1.2 Add hostile archive fixtures (zip-slip `..`, absolute paths, backslash separators, truncated/CRC-corrupt streams) to `helm-testkit`; verify `cargo test -p helm-vfs` returns typed errors with zero panics.

## 2. Operation engine (`helm-ops`)

- [x] 2.1 Implement `JobRequest::Unpack` with path containment, `each_to_separate_subdir`, `preserve_paths`, wildcard filter, `ConflictPolicy`, cancellation, and semantic undo receipts; verify with `cargo test -p helm-ops` using `FakeVfs` and fault injection.
- [x] 2.2 Implement `JobRequest::TestArchive` as a read-only streaming verification job that leaves the undo and redo stacks untouched; verify with `cargo test -p helm-ops` covering valid, corrupt, encrypted, and cancelled runs.
- [x] 2.3 Extend `JobRequest::Pack` to accept `.7z` with atomic staging/publish and cancellation safety; verify `cargo test -p helm-ops pack`.

## 3. Core, API, and CLI

- [ ] 3.1 Register `file.unpack` and `file.archive_test` in `helm-core`, bind `Alt+F9` and `Alt+Shift+F9` in `default.toml`, add additive `helm-api` shapes, and update registry/keymap/API snapshots; verify `cargo test -p helm-api` and `cargo test -p helm-core`.
- [ ] 3.2 Add `helm-cli unpack`, `helm-cli archive-test`, and `.7z` coverage for `helm-cli pack`; verify end-to-end product loop in `cargo test -p helm-cli`.

## 4. Desktop, TUI, and docs

- [ ] 4.1 Regenerate desktop API types and add `Alt+F9` Unpack dialog (destination, each-to-subfolder, preserve paths, wildcard filter) and `Alt+Shift+F9` Test Archive result dialog; verify frontend tests, contrast gate, and `vite build`.
- [ ] 4.2 Add TUI `Alt+F9` Unpack prompt and `Alt+Shift+F9` Test Archive summary view; verify `cargo test -p helm-tui`.
- [ ] 4.3 Update `docs/tc-migration.md`, `docs/user-guide.md`, and `docs/roadmap.md`; verify workspace clippy, `cargo fmt --check`, and non-soak workspace tests pass.
