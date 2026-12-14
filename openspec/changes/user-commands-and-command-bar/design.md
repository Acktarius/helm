## Context

See `proposal.md` — Why and `docs/roadmap.md` R7. Helm already ships:
- `helm-platform::process_runner::ProcessRunner` (ADR-0199): shell-free detached process execution and temp path-list creation/pruning.
- **Command Dock** (ADR-0161): the bottom command row (`[ui] command_dock`), `Ctrl+Enter`/`Ctrl+Shift+Enter` insertion, folder-ranked history, bounded capture run drawer (`CmdlineRuns` + `RunHandle` + OS job-object/process-group Stop), and `TerminalLauncher` handoff (ADR-0046).
- Validated parameterized keybindings (`hotlist.go`, ADR-0125) and one global toolbar strip (`Toolbar.tsx`, ADR-0101).

Phase 2 builds **User Commands** directly on these existing seams so there is one process runner, one output drawer, one bottom command line, and one toolbar strip.

## Goals / Non-Goals

**Goals:**
- Make filenames with spaces, quotes, `&`, `|`, `;`, `$()`, or Unicode 100% safe when passed to user commands via structured argv substitution.
- Keep user commands strictly user-owned (stored in Helm's user config dir; NEVER loaded automatically from repository/project files like `.helm/commands.toml` or `.helm/places.toml`, preserving ADR-0135's zero-command-execution guarantee for project places).
- Reuse `helm-platform::process_runner::ProcessRunner` and Command Dock's `CmdlineRuns` drawer so captured user commands stream live with Stop/Copy/exit-code/pane-refresh and require zero duplicate UI.
- Ship practical cross-platform VCS preset examples (`git status`, `git pull`, `git push`, `git log`, `svn status`, `svn update`, etc.) in `commands.toml.example` and the Settings UI preset helper as the Phase 2 cross-platform companion to `vcs-quick-actions` (ADR-0199).

**Non-Goals:**
- Building a second bottom command bar alongside Command Dock (Command Dock ADR-0161 already owns that surface).
- Loading or executing commands from `.helm/commands.toml`, `.helm/places.toml`, or any untrusted repository file.
- Embedding a full interactive PTY/terminal emulator (`run_mode = "terminal"` hands off to `TerminalLauncher`; `run_mode = "capture"` feeds the bounded Command Dock run drawer).
- Scripting/plugin APIs inside Helm core (tracked separately under roadmap R14).

## Decisions

1. **Structured argv expansion, never string-interpolated shell commands.**
   - *Rationale:* Each entry in `commands.toml` provides `program = "git"` and `args = ["diff", "{cursor_path}"]`. `{selected_paths}` splices one OS path per argv element (refusing partial string embedding like `--arg={selected_paths}` with a clear validation error); `{selected_list_file}` writes a private temp UTF-8 file (`0o600` on Unix, exclusive `create_new(true)` in OS temp dir, one path per line) and substitutes its path. Because `detached` and `capture` pass argv directly to `std::process::Command` without a shell, hostile filenames cannot inject commands. For `run_mode = "terminal"`, argv tokens are individually quoted for the active `ShellGrammar` (`PowerShell` / `Cmd` / `Posix`) before handoff to `TerminalLauncher`.

2. **Extend `ProcessRunner` with `spawn_capture` returning `RunHandle` and reuse `CmdlineRuns`.**
   - *Rationale:* ADR-0199 already established `helm-platform::process_runner::ProcessRunner` as the shared launcher; ADR-0161 already established `helm_platform::shell::RunHandle` + `CmdlineRuns` for bounded capture (up to 5 runs, 1,000 lines / 64 KiB display tail, OS process-tree Stop, pane refresh on exit). Extending `ProcessRunner::spawn_capture(&self, spec: &ProcessSpec) -> Result<RunHandle, ProcessLaunchError>` keeps `detached` and `capture` on one shell-free runner and displays captured user commands directly inside the existing Command Dock run drawer across Desktop, TUI, and CLI.

3. **Local-only path guard for OS-path placeholders and working directories.**
   - *Rationale:* Placeholders like `{active_dir}`, `{inactive_dir}`, `{cursor_path}`, `{selected_paths}`, `{selected_list_file}`, and `cwd = "active_dir" | "inactive_dir"` require `VfsProvider::to_os_path` (stripping Win32 `\\?\` / `\\?\UNC\` verbatim prefixes via the shared normalizer). Invoking a command requiring OS paths on a non-local pane (SFTP/archive) fails with a typed refusal before spawning.

4. **Two-step confirmation for `confirm = true` commands.**
   - *Rationale:* When `confirm = true` and `confirmed = false`, `user_command.run` returns a typed confirmation-required outcome containing the resolved program, argv, cwd, and target count (spawning nothing). The frontend or CLI displays the exact preview and re-dispatches with `confirmed = true` once accepted.

5. **Validated `ui.pinned_commands` on the single global toolbar (ADR-0101).**
   - *Rationale:* `settings.toml` v1 gains additive `ui.pinned_commands: Vec<String>` (default empty, max 32 unique valid command IDs). The desktop global toolbar renders up to a compact cap inline (e.g., 4 buttons) and overflows any remaining pinned commands into a single compact menu button so the toolbar stays single-row and calm.

6. **Validated keymap binding args (`user_command.run` with `{ id = "..." }`, ADR-0125).**
   - *Rationale:* Register `UserCommandBindingArgs { id: String }` as `binding_args_schema` on `user_command.run` so `keymap.toml` bindings validate `id` syntax at load time and `keymap/details.rs` shows the bound user command cleanly.

## Risks / Trade-offs

- [User configures a destructive command like `rm -rf {selected_paths}` and triggers a hotkey by accident] → `confirm = true` returns a preview before spawn; commands are never loaded from untrusted repository files.
- [Leftover `{selected_list_file}` temp files for detached processes that outlive Helm] → Delete immediately on spawn failure and prune stale `helm-user-cmd-paths-*` files older than 24 hours via `prune_stale_list_files` (matching ADR-0199).
- [Pinned toolbar strip could bloat the single global toolbar (ADR-0101)] → Cap visible inline pinned buttons and overflow extras into a compact dropdown menu so minimum-window width and toolbar audits stay green.
