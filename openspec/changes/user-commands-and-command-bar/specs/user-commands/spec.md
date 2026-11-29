## Purpose

Defines structured, user-owned external commands (`commands.toml`) with safe argv placeholder expansion, keybinding/palette dispatch, and optional desktop toolbar pinning.

## ADDED Requirements

### Requirement: User commands load from a versioned user-owned TOML store
Helm SHALL load user commands from a versioned `commands.toml` in the user's Helm config directory (never from project/repository folders). Each command SHALL declare a stable `id`, `title`, `program`, structured `args` array, `cwd` mode (`active_dir`, `inactive_dir`, or explicit path), `run_mode` (`detached`, `terminal`, or `capture`), and optional `confirm: bool`. Malformed files or duplicate IDs SHALL fail fast with clear typed diagnostics rather than silently dropping commands.

#### Scenario: Valid commands.toml loads and validates
- **WHEN** `commands.toml` declares a valid user command `id = "open-git-gui"`
- **THEN** `Query::UserCommands` lists `open-git-gui` and `user_command.run` can resolve it by ID

#### Scenario: Project folders cannot supply executable user commands
- **WHEN** a repository contains `.helm/commands.toml`
- **THEN** Helm ignores it and never loads or executes commands from repository-local files

### Requirement: Placeholder expansion preserves argv boundaries without shell interpolation
When executing a user command via `user_command.run`, Helm SHALL expand typed placeholders (`{active_dir}`, `{inactive_dir}`, `{cursor_path}`, `{cursor_name}`, `{cursor_stem}`, `{selected_paths}`, `{selected_list_file}`) directly into process `argv` entries without passing the command through a system shell. `{selected_paths}` SHALL splice one argument per selected item; `{selected_list_file}` SHALL write a private UTF-8 temp file (one path per line) and pass its path. Filenames containing spaces, quotes, or shell metacharacters MUST be passed literally as single arguments. Invoking a command requiring OS paths on a non-local pane (SFTP/archive) MUST fail with a typed error before spawning.

#### Scenario: Hostile filename passes safely as one literal argv element
- **WHEN** a user command with `args = ["--inspect", "{cursor_path}"]` runs on a local file named `a & echo pwned; $(id).txt`
- **THEN** the platform runner port receives `program` and exactly two arguments (`--inspect` and the literal OS path) without shell invocation

#### Scenario: Non-local target is refused cleanly before spawn
- **WHEN** a user command referencing `{cursor_path}` is invoked while the cursor is on an SFTP path
- **THEN** `user_command.run` fails with a typed non-local refusal and spawns no process
