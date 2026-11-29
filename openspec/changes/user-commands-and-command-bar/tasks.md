## 1. Platform runner and core user-command store

- [ ] 1.1 Extend `helm-platform` process launcher port with injectable `detached`, `terminal`, and bounded `capture` (timeout + 1 MiB output cap) execution plus private temp list-file helper; verify `cargo test -p helm-platform` using fakes.
- [ ] 1.2 Implement versioned `commands.toml` loader/validator and committed `commands.toml.example` in `helm-core`, plus shell-free placeholder expander (`{active_dir}`, `{inactive_dir}`, `{cursor_path}`, `{cursor_name}`, `{cursor_stem}`, `{selected_paths}`, `{selected_list_file}`); verify unit tests cover hostile filenames, list-file generation, non-local refusal, and repo-file isolation.
- [ ] 1.3 Implement `user_command.run`, command-bar state/history/submit, `ui.command_bar_visible` & `ui.pinned_commands` settings, validated keymap args, and `helm-api`/registry snapshots; verify `cargo test -p helm-api` and `cargo test -p helm-core`.

## 2. CLI, Desktop, TUI, and docs

- [ ] 2.1 Add `helm-cli user-commands list/validate/run` with product-loop integration tests in `cargo test -p helm-cli`.
- [ ] 2.2 Regenerate desktop API types and implement the optional bottom command bar (`Ctrl+Enter` / `Ctrl+Shift+Enter`), Settings → User Commands manager, optional pinned toolbar actions, and capture-output viewer; verify Vitest tests, contrast gate, row-motion gate, and `vite build`.
- [ ] 2.3 Surface saved user commands in the TUI command palette and optional TUI command bar; verify `cargo test -p helm-tui`.
- [ ] 2.4 Update `docs/user-guide.md`, `docs/tc-migration.md`, and `docs/roadmap.md` (R7); verify workspace clippy, `cargo fmt --check`, and non-soak workspace tests pass.
