## ADDED Requirements

### Requirement: Automatic tool wiring for unified roots

When a user sets up a unified managed root with automatic tool setup enabled, Helm SHALL enable all bundled tool profiles (`cargo`, `sccache`, `go`, `gradle`, `npm`, `pnpm`, `pip`, `uv`, `jest`, `vitest`, `playwright`) and map `sessions.root`, `sessions.caches`, and `sessions.scratch` to that root without requiring manual per-tool configuration.

#### Scenario: Unified root enables bundled tools automatically

- **WHEN** the user creates a unified managed root with automatic tool setup selected
- **THEN** `managed.toml` records the bundled profiles and session locations pointing to that root, and `managed env --repo <repo>` emits the expanded tool variables immediately

### Requirement: Helm-launched shells inherit managed tool rules

When automatic tool environment injection is enabled (`sessions.auto_env = true`), shells opened with `shell.open_terminal` (F9) and commands run in the Command Dock SHALL automatically inherit the managed session environment for the active local repository so Cargo, Go, Gradle, npm, pnpm, pip, uv, Playwright, and sccache write into the managed root without manual shell commands.

#### Scenario: Terminal launched from a Rust repo uses the managed root

- **WHEN** `sessions.auto_env` is enabled and the user opens a terminal from a local Cargo worktree
- **THEN** the launched terminal receives `CARGO_TARGET_DIR` and `TMP`/`TEMP`/`TMPDIR` inside the managed root and records a session lease

### Requirement: Reversible shell-hook setup for external shells and agents

`helm-cli managed shell-hook print|install|remove` SHALL preview, install, or cleanly remove a clearly delimited marker block in the user's chosen shell profile (PowerShell, Bash, Zsh, Fish) so external terminals and coding agents automatically apply the managed tool environment. `install` SHALL require explicit user confirmation (never run silently), SHALL support `--dry-run`, and `remove` SHALL restore the profile without touching user lines outside the Helm marker block. Tools whose outputs have no global environment variable (such as Jest coverage or repo-local Vitest caches) SHALL be explicitly listed as handled via scan/adopt or project rules rather than hidden config edits.

#### Scenario: Preview and uninstall shell hook cleanly

- **WHEN** the user runs `managed shell-hook install --shell pwsh --dry-run` followed by `install` and `remove`
- **THEN** `--dry-run` prints the exact marker block without writing, `install` appends only the delimited block, and `remove` deletes only that block leaving the rest of the profile byte-identical
