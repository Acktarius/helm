## 1. Core settings, commands, and keymap

- [ ] 1.1 Add `tools.open_created_file_in_editor: bool` (default `false`) to `helm-core` settings store and `helm-api` `ToolsSettingsSnapshot` / `UpdateSettings`; verify `cargo test -p helm-api` and `cargo test -p helm-core settings`.
- [ ] 1.2 Extend `FileCreateArgs` with optional `open_in_editor: Option<bool>` and trigger `file.edit` via the platform editor port only after clean local create publication; verify with `FakeVfs` + `FakeEditor` unit tests covering success, existing-file failure, and non-local creation.
- [ ] 1.3 Implement `select.calculate_all_dir_sizes` over the existing async dir-size worker with cancellation on navigation/rescan; verify with `FakeVfs` tests asserting all uncomputed dirs populate `dir_size_computed = true` without altering selection.
- [ ] 1.4 Implement `select.same_extension` and `select.deselect_same_extension` using `ListingTable` extension semantics; verify unit tests cover matching files, extensionless files, dotfiles, directories, and `..` refusal.
- [ ] 1.5 Implement `nav.match_other_pane` preserving typed `PaneRoute` and active pane focus; verify with local, archive, and find-overlay unit tests in `helm-core`.
- [ ] 1.6 Add default keymap bindings (`Alt+Shift+Enter`, `Ctrl+Equal`, `Alt+Num +`, `Alt+Num -`, `Num /`) in `default.toml`, update registry/keymap snapshots, and verify `cargo test -p helm-core keymap` and `command`.

## 2. Headless CLI product loop

- [ ] 2.1 Wire `helm-cli create --open-editor`, `settings set tools.open_created_file_in_editor`, and workspace commands for all-dir-sizes, same-extension selection, and match-other-pane; verify end-to-end with `cargo test -p helm-cli` integration tests asserting domain state.

## 3. Desktop and TUI presentation

- [ ] 3.1 Regenerate desktop API types, add "Open in editor" checkbox to desktop Shift+F4 dialog and Settings → Tools toggle, and forward `Num /`, `Alt+Num +`, `Alt+Num -`, `Alt+Shift+Enter`, and `Ctrl+Equal` chords; verify frontend Vitest tests, contrast gate, and `vite build`.
- [ ] 3.2 Add "Open in editor" toggle to TUI Shift+F4 prompt and Settings screen; verify `cargo test -p helm-tui`.

## 4. Docs and verification

- [ ] 4.1 Update `docs/tc-migration.md` and `docs/user-guide.md` for the five bindings and `Shift+F4` option; verify workspace clippy, `cargo fmt --check`, and non-soak workspace tests pass.
