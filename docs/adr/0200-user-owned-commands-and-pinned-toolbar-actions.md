# 0200. User-owned commands (`commands.toml`) and pinned toolbar actions

- **Status**: Accepted
- **Date**: 2026-12-14
- **Area**: `helm-platform`, `helm-api`, `helm-core`, `helm-cli`, `helm-desktop`, `helm-tui`
- **Related**: `openspec/changes/archive/2026-12-14-user-commands-and-command-bar/`, [ADR-0125](0125-key-bindings-carry-validated-favorite-arguments.md), [ADR-0161](0161-own-command-runs-in-the-workspace.md), [ADR-0199](0199-external-vcs-quick-actions-via-shared-process-runner.md)

## Context

Power users migrating from Total Commander want to define their own external tool commands, pin a small set of frequent actions to the toolbar, bind them to key chords, and run cross-platform Git/SVN workflows without waiting for bespoke per-tool adapters. Command Dock (ADR-0161) already ships the bottom command bar, `Ctrl+Enter`/`Ctrl+Shift+Enter` insertion, folder-ranked history, and the live output drawer, and ADR-0199 established a shared, shell-free `ProcessRunner` in `helm-platform`. Adding User Commands needed to reuse both seams rather than introduce a second command bar, a second process launcher, or a second output drawer, while keeping untrusted repository folders unable to supply executable commands.

## Decision

Store user-defined commands in a user-owned `commands.toml` file beside `settings.toml`, execute them through the shared `ProcessRunner` and Command Dock drawer, and expose optional toolbar pinning via `[ui] pinned_commands`:

1. **Strict user-only store boundary.** `commands.toml` (versioned schema `version = 1`) is loaded solely from the user configuration directory (`SettingsStore::user_commands_path()`). Helm never loads commands from a repository's `.helm/` folder. Malformed files degrade gracefully with a load diagnostic without blocking startup or overwriting the user's file.
2. **Shell-free execution and shared Command Dock capture.** `detached` and `capture` modes expand placeholders (`{active_dir}`, `{inactive_dir}`, `{cursor_path}`, `{cursor_name}`, `{cursor_stem}`, `{selected_paths}`, `{selected_list_file}`) directly into an `OsString` argv with no shell interpolation. `{selected_list_file}` uses structured `ListFileArgSlot` segments (never string sentinel search/replace) to preserve non-UTF-8 prefixes losslessly and avoid rewriting real filenames. `ProcessRunner::spawn_capture` reuses `helm_platform::shell::spawn_captured_command` and feeds the resulting `RunHandle` directly into `CmdlineRuns`, giving Desktop, TUI, and CLI one unified output drawer with Stop, exit code, and post-exit pane refresh.
3. **Safe terminal handoff.** `terminal` mode quotes every argv element through Command Dock's `quote_literal` (doubling PowerShell ASCII and smart single quotes U+2018–U+201B, arming Cmd `%HELM_CMDLINE_PERCENT%`, and refusing line breaks or non-UTF-8 arguments instead of lossy substitution).
4. **Core-enforced confirmation across every entry point.** When `confirm = true`, `Workspace::run_user_command` returns `UserCommandRunOutcome::ConfirmationRequired { plan }` before any spawn. Both `Command::RunUserCommand` (palette, item/folder context menus with captured `ContextScope`, toolbar pins, `helm-cli user-commands run`) and `Command::Execute { id: "user_command.run" }` (ADR-0125 keymap bindings) return `QueryResult::UserCommandOutcome` so Desktop's modal `UserCommandConfirmDialog` (`showModal()`) and TUI's visible warning banner (`y`/`Enter` confirm, `Esc` cancel) enforce explicit confirmation and preserve launch notices and dock selection.
5. **Bounded single-row toolbar pins.** `[ui] pinned_commands` (additive in `settings.toml` v1, default empty, max 32 entries, `user:<id>` prefix for user commands) renders at most 4 inline buttons on the single-row desktop toolbar and moves any remainder into one overflow menu, keeping the toolbar empty of pins by default.

## Alternatives considered

- **Shipping a second command bar alongside Command Dock** — rejected because Command Dock (ADR-0161) already delivers the bottom command row, history, insertion shortcuts, and run drawer; building a second bar would duplicate UX and state.
- **Creating a separate user-command output drawer** — rejected because reusing `CmdlineRuns` gives Desktop, TUI, and CLI one Stop/Copy/output-cap/pane-refresh surface with zero parallel process supervisors.
- **Loading repo-local `.helm/commands.toml`** — rejected because browsing an untrusted repository could inject arbitrary programs into menus or keybindings.
- **Replacing `{selected_list_file}` via a magic string sentinel** — rejected because a real filename containing the sentinel would be rewritten and non-UTF-8 arguments would be corrupted via `to_string_lossy()`.

## Consequences

### Positive
- One shared `ProcessRunner` (ADR-0199) and one shared `CmdlineRuns` drawer (ADR-0161) cover VCS quick actions, Command Dock runs, and User Commands across Windows, macOS, and Linux.
- Cross-platform Git/SVN/tool presets are one click away in Settings → Tools → User commands and testable headlessly via `helm-cli user-commands list|validate|run --dry-run --json`.
- Zero new default key chords (P3); any user command can be bound in `keymap.toml` via `command = "user_command.run"` and `args = { id = "<id>" }`.

### Negative
- `terminal` mode requires UTF-8-representable argv elements so shell quoting stays exact and refuses non-UTF-8 paths instead of silently mangling them; users needing raw OS paths can use `detached` or `capture`.

### Neutral
- `[ui] pinned_commands` is additive in `settings.toml` v1 without a schema version bump.
- `commands.toml` ships with a checked-in `crates/helm-core/commands.toml.example`.

## References

- Archive: `openspec/changes/archive/2026-12-14-user-commands-and-command-bar/`
- Example schema: `crates/helm-core/commands.toml.example`
- Settings contract: `docs/settings-ux.md`, `docs/agent-settings-guide.md`
