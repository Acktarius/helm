## 1. Platform runner capture extension

- [x] 1.1 Extend `helm-platform::process_runner` (`ProcessRunner`) with shell-free `spawn_capture(&self, spec: &ProcessSpec) -> Result<RunHandle, ProcessLaunchError>` reusing `helm_platform::shell` job-object/process-group isolation, `USER_CMD_PATH_LIST_PREFIX`, private `0600`/exclusive UTF-8 list-file creation helper (`create_temp_list_file`), and `FakeProcessRunner` capture scripting; verify `cargo test -p helm-platform --lib process_runner::`.

## 2. Core user-command store, placeholder expander & settings

- [ ] 2.1 Implement versioned `commands.toml` loader/validator/saver in `helm-core` (`user_commands.rs`) + committed `crates/helm-core/commands.toml.example` (including cross-platform Git/SVN presets), strictly scoped to user config dir (ignoring `.helm/commands.toml`); verify unit tests cover valid load, duplicate IDs, malformed TOML, unknown placeholders, save round-trip, and repo-file isolation.
- [ ] 2.2 Implement shell-free placeholder expander (`{active_dir}`, `{inactive_dir}`, `{cursor_path}`, `{cursor_name}`, `{cursor_stem}`, `{selected_paths}`, `{selected_list_file}`) with Win32 `\\?\` normalization, non-local SFTP/archive refusal, hostile filename safety (`a & echo pwned; $(id).txt`), and safe per-shell argv quoting for `terminal` handoff; verify unit tests in `helm-core`.
- [ ] 2.3 Add additive `ui.pinned_commands: Vec<String>` to `helm-core` `settings.rs` (`settings.toml` v1, default empty, validated max/format) and `settings.toml.example`; verify `cargo test -p helm-core --lib settings`.

## 3. API contract, command registry, keymap & workspace dispatch

- [ ] 3.1 Add additive `helm-api` shapes (`Query::UserCommands`, `UserCommandSnapshot`, `UserCommandsSnapshot`, `UserCommandDefinition`, `UserCommandCwd`, `UserCommandRunMode`, `UserCommandRunPlan`, `UserCommandRunOutcome`, `Command::SaveUserCommands`, `Command::SetPinnedCommands`, `UiSettingsSnapshot.pinned_commands`) and update `public_api_schema_snapshot.snap`; verify `cargo test -p helm-api --lib`.
- [ ] 3.2 Register `user_command.run` in `helm-core` `catalog.rs` with validated `UserCommandBindingArgs { id }` (ADR-0125, `keymap/details.rs` support, no default chord) and update `registry_snapshot.snap`; verify `cargo test -p helm-core --lib catalog` and `keymap::default::tests::`.
- [ ] 3.3 Wire `Workspace` user-command store lifecycle, `Query::UserCommands`, `Command::SaveUserCommands`, `Command::SetPinnedCommands`, and `user_command.run` execution (`dry_run`, `confirm` preview/confirmation, `detached` via `ProcessRunner::spawn_detached`, `capture` via `ProcessRunner::spawn_capture` feeding into `CmdlineRuns` drawer, `terminal` via `TerminalLauncher`, captured `ContextScope` support, and stale list-file pruning); verify unit tests in `helm-core`.

## 4. Headless CLI (`helm-cli`)

- [ ] 4.1 Add `helm-cli user-commands list|validate|run <id> [--dry-run] [--confirm] [--json]` and `ui.pinned_commands` in `helm-cli settings get/set/show`; add product-loop integration tests in `apps/helm-cli/tests/user_commands.rs` (registered in `tests/integration.rs`) and `settings_json_dry_run.rs`; verify `cargo test -p helm-cli --test integration user_commands::` and `settings_json_dry_run::`.

## 5. Desktop UI & TUI

- [ ] 5.1 Regenerate desktop API types (`npm run generate:api`), wire `user_command.run` / `Query::UserCommands` / `SaveUserCommands` / `SetPinnedCommands` in `main.tsx`, add confirmation dialog for `confirm = true` user commands, and route `capture` runs to auto-focus/select the run in `CommandDock`; surface user commands in `Ctrl+P` palette and context menus.
- [ ] 5.2 Add Settings → Tools → User Commands manager (view/add/edit/delete/validate, built-in cross-platform VCS preset templates, pin/unpin toggle, Reset to default, `settingsSearch.ts` entry) and optional pinned user actions on `Toolbar.tsx` (single-row cap + overflow menu); verify Vitest tests, contrast gate, row-motion gate, icon-clamp, text-fit, command-boundary audit, and `npm run build`.
- [ ] 5.3 Surface saved user commands in `apps/helm-tui` command palette (with `confirm` and `capture` runs visible in TUI Command Dock output view) and add unit tests in `cargo test -p helm-tui --lib`.

## 6. Docs & Verification

- [ ] 6.1 Update `docs/user-guide.md`, `docs/tc-migration.md`, `docs/agent-settings-guide.md`, `docs/settings-ux.md`, `docs/developer-tools-plan.md`, and `docs/roadmap.md` (R7).
- [ ] 6.2 Run product-loop E2E (`e2e.json`), `cargo fmt --check`, `cargo clippy --workspace --all-targets --jobs 2 -- -D warnings`, affected crate/CLI/TUI/frontend tests, and Forge reviews.
