## Why

Total Commander power users customize their workflow with reusable **User Commands** (`docs/roadmap.md` R7) — external tools and custom VCS presets receiving active/inactive pane directories, cursor filename, or selected file lists, invoked from the command palette, keybindings, context menu, CLI, or pinned buttons on the toolbar.

Helm already ships the bottom **Command Dock** (ADR-0161: bottom command row, `Ctrl+Enter`/`Ctrl+Shift+Enter` insertion, folder-ranked history, bounded captured run drawer, and terminal handoff) and the shared shell-free `ProcessRunner` from `vcs-quick-actions` (ADR-0199). This Phase 2 change adds structured, user-owned `commands.toml` commands, pinned toolbar actions, and cross-platform/custom VCS presets directly on top of those existing seams — without duplicating the Command Dock.

## What Changes

- **Structured User Commands (`commands.toml`):**
  - Introduce a versioned, reviewable TOML store (`commands.toml` in the user's Helm config directory + committed `crates/helm-core/commands.toml.example`, including cross-platform Git/SVN presets) defining user commands with `id`, `title`, `program`, structured `args: Vec<String>` using typed placeholders (`{active_dir}`, `{inactive_dir}`, `{cursor_path}`, `{cursor_name}`, `{cursor_stem}`, `{selected_paths}`, `{selected_list_file}`), `cwd` (`active_dir` | `inactive_dir` | explicit), `run_mode` (`detached` | `terminal` | `capture`), and optional `confirm: bool`.
  - Arguments execute strictly as an argv vector without invoking a shell for `detached` and `capture` (and safely shell-quoted for `terminal` handoff), eliminating filename-based shell injection even on filenames containing spaces, quotes, `$`, `&`, `|`, or `;`.
  - Never load or execute commands from repository/project folders (e.g. `.helm/commands.toml`), preserving ADR-0135's strict boundary.
- **Unified Process Runner & Command Dock Run Drawer Reuse:**
  - Extend `helm-platform::process_runner::ProcessRunner` (ADR-0199) with `spawn_capture` returning `helm_platform::shell::RunHandle` (using the same OS process-group/job-object stop mechanism as Command Dock) and private `0600`/exclusive UTF-8 temp list files (`{selected_list_file}`).
  - Route `run_mode = "capture"` user commands straight into the existing **Command Dock run drawer** (`CmdlineRuns`, ADR-0161), giving Desktop, TUI, and CLI one unified bounded output drawer with Stop, Copy, exit code, and pane refresh on exit — zero duplicate output UI.
  - Route `run_mode = "terminal"` through `TerminalLauncher` (ADR-0046).
- **Command Registry, Keymap, Pinned Toolbar & Settings:**
  - Register `user_command.run` (with validated `id` binding argument matching ADR-0125, plus `dry_run`, `confirmed`, and optional `scope` for context menus).
  - Add `ui.pinned_commands: Vec<String>` (default empty, additive in `settings.toml` v1) controlling optional pinned user-action buttons on the single global toolbar strip (ADR-0101, capped cleanly with an overflow dropdown).
  - Expose saved user commands in `Ctrl+P`, context menu (pinned/user section), Settings → Tools → User Commands (with built-in cross-platform VCS preset templates), `helm-cli user-commands list|validate|run [--dry-run] [--json]`, and TUI command palette.
- **Scope note (superseded half):** The original proposal's bottom command bar (`command-bar`, `ui.command_bar_visible`, `command_bar.insert_name/path/submit`) was already delivered by **Command Dock** (ADR-0161) and is intentionally omitted here to avoid duplicate chrome or keybinding clashes.

## Capabilities

### New Capabilities

- `user-commands`: Versioned structured user-command definitions (`commands.toml`) with safe argv placeholder expansion, `detached`/`terminal`/`capture` execution (routing `capture` into the Command Dock run drawer), confirmation gating, keybinding/palette/CLI/context-menu dispatch, and optional pinned toolbar actions.

### Modified Capabilities

- `command-registry`: Register `user_command.run` (with validated `{ id }` binding args) cleanly in the shared command catalog.
- `settings-store`: Add additive `ui.pinned_commands: Vec<String>` (default empty) to `settings.toml` v1 with validation, Settings search, and `helm-cli settings` support.
- `keymap`: Support binding chords in `keymap.toml` to `user_command.run` with validated `{ id = "<command-id>" }` arguments (matching ADR-0125).
- `frontend-api`: Additive `Query::UserCommands`, `UserCommandSnapshot`, `UserCommandRunPlan` / `UserCommandRunOutcome`, `Command::SaveUserCommands`, `Command::SetPinnedCommands` (and `UiSettingsSnapshot.pinned_commands`), guarded by the API schema snapshot.

## Impact

- `crates/helm-platform`: Extend `ProcessRunner` (`process_runner.rs`) with `spawn_capture` returning `RunHandle` and `USER_CMD_PATH_LIST_PREFIX` private UTF-8 list-file support; add `FakeProcessRunner` capture support.
- `crates/helm-core`: `user_commands` store (`commands.toml` loader/validator/saver + `commands.toml.example` with cross-platform VCS presets), shell-free placeholder expander, `user_command.run` dispatch + `CmdlineRuns` capture integration, `ui.pinned_commands` setting, ADR-0125 keymap binding validation, and registry snapshot update.
- `crates/helm-api`: Additive user-command query/command/event shapes and schema snapshot update.
- `apps/helm-cli`: `helm-cli user-commands list|validate|run <id> [--dry-run] [--confirm] [--json]` and `helm-cli settings get/set ui.pinned_commands`.
- `apps/helm-desktop`: Regenerated API types, Settings → User Commands manager (with VCS preset templates & pin toggle), optional pinned user actions on `Toolbar.tsx` (with overflow menu), `Ctrl+P` / context menu user-command entries + confirmation modal, and capture output flowing directly into `CommandDock`.
- `apps/helm-tui`: Saved user commands in the TUI command palette and capture output flowing directly into the TUI Command Dock run viewer.
- Docs: `crates/helm-core/commands.toml.example`, `docs/user-guide.md`, `docs/tc-migration.md`, `docs/agent-settings-guide.md`, `docs/settings-ux.md`, `docs/developer-tools-plan.md`, `docs/roadmap.md` (R7).

## Decision record

- [ADR-0200](../../../../docs/adr/0200-user-owned-commands-and-pinned-toolbar-actions.md) — User-owned commands (`commands.toml`) and pinned toolbar actions.
