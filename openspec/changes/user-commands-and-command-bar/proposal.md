## Why

Total Commander power users customize their workflow with two tightly connected extensibility features (`docs/roadmap.md` R7): **User Commands** (reusable external tools receiving active/inactive pane directories, cursor filename, or selected file lists — invoked via command palette, keybinding, or an optional pinned toolbar strip) and a compact **Bottom Command Line** where `Ctrl+Enter` / `Ctrl+Shift+Enter` drop filenames or full paths straight into a quick command targeting the active directory.

## What Changes

- **Structured User Commands (`commands.toml`):**
  - Introduce a versioned, reviewable TOML store (`commands.toml` + committed `.example`) defining user commands with `id`, `title`, `program`, structured `args: Vec<String>` using typed placeholders (`{active_dir}`, `{inactive_dir}`, `{cursor_path}`, `{cursor_name}`, `{cursor_stem}`, `{selected_paths}`, `{selected_list_file}`), `cwd` (`active_dir` | `inactive_dir` | explicit), `mode` (`detached` | `terminal` | `capture`), and optional `confirm: bool`.
  - Arguments execute strictly as an argv vector without invoking a shell by default, eliminating filename-based shell injection even on filenames containing spaces, quotes, `$`, or `;`.
  - Expose saved user commands through `user_command.run` (bindable in `keymap.toml` with validated command IDs, matching ADR-0125's favorite-binding pattern), the command palette (`Ctrl+P`), context menu, `helm-cli`, and an optional pinned user-actions toolbar strip.
- **Optional Bottom Command Bar (`ui.command_bar_toggle`, `command_bar.insert_name` / `command_bar.insert_path`):**
  - Optional TC-style command strip (hidden by default to preserve Helm's calm workspace chrome; toggleable via `ui.command_bar_visible` setting or command palette) showing the active local directory prompt, command input with bounded history, and `Ctrl+Enter` (insert cursor filename) / `Ctrl+Shift+Enter` (insert full path) when the bar is visible.
  - Submitting a command bar line parses argv directly (or dispatches explicitly to the user's configured terminal when requested) and refuses non-local pane directories clearly rather than running in an unexpected working directory.

## Capabilities

### New Capabilities

- `user-commands`: Versioned structured user-command definitions with safe argv placeholder expansion, keybinding/palette integration, and optional pinned desktop actions.
- `command-bar`: Optional TC-style bottom command line with filename/path insertion (`Ctrl+Enter` / `Ctrl+Shift+Enter`), bounded history, and active-directory execution.

### Modified Capabilities

- `command-registry`: expose `user_command.run` and command-bar commands cleanly in the shared registry.
- `settings-store`: add `ui.command_bar_visible` (bool, default `false`) and `ui.pinned_commands` (ordered list of command/user-command IDs).
- `keymap`: add `Ctrl+Enter` / `Ctrl+Shift+Enter` scoped command-bar insertion behavior (without breaking Favorites picker local dialog chords) and document defaults.
- `frontend-api`: additive `Query::UserCommands`, `UserCommandSnapshot`, `user_command.*` commands, and command-bar execution/history APIs.

## Impact

- `crates/helm-platform`: injectable process runner port extending the existing launcher abstraction for `detached`, `terminal`, and bounded `capture` execution with list-file creation/cleanup.
- `crates/helm-core`: `commands.toml` loader/validator, safe placeholder expansion (no shell interpolation), command-bar history & execution dispatch, `settings.toml` fields, snapshots.
- `crates/helm-api`: additive user-command & command-bar command/query shapes; snapshots.
- `apps/helm-cli`, `apps/helm-desktop`, `apps/helm-tui`: CLI `commands list/run/validate`, desktop optional command bar, Settings → User Commands editor, optional pinned toolbar strip, and TUI user-command palette integration.
- Docs: `commands.toml.example`, `docs/user-guide.md`, `docs/tc-migration.md`, `docs/roadmap.md` (R7).
