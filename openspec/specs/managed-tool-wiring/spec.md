# managed-tool-wiring Specification

## Purpose
Let users opt into and reverse Helm-owned tool paths and agent hooks independently of disk monitoring and cleanup.

## Requirements

### Requirement: Stable tool variables in the user environment

`helm-cli managed wiring repair` SHALL write every stable variable of the enabled tool profiles — a profile value that uses only `{caches}` or `{scratch}` — expanded against the configured session locations, to the persistent user environment: `HKCU\Environment` on Windows followed by an environment-change broadcast, and `~/.config/environment.d/50-helm-managed.conf` on Linux. It SHALL NOT write per-worktree or per-session values (`CARGO_TARGET_DIR`, `TMP`, `TEMP`, `TMPDIR`, `HELM_SESSION_*`) unless system-wide temp is on. On macOS the item SHALL be reported as unsupported with the shell hook as the fix.

#### Scenario: Cache variables reach a newly started program

- **WHEN** a unified location with auto-configure is set up and `managed wiring repair` runs on Windows
- **THEN** `HKCU\Environment` holds `SCCACHE_DIR`, `npm_config_cache`, `PIP_CACHE_DIR`, `UV_CACHE_DIR`, `GOCACHE`, `GRADLE_USER_HOME`, `PLAYWRIGHT_BROWSERS_PATH` and `pnpm_config_store_dir` under the location's cache folder, and a `powershell -NoProfile` started with a fresh user environment sees them

#### Scenario: Per-worktree build folder stays out

- **WHEN** the cargo profile is enabled and repair runs
- **THEN** `CARGO_TARGET_DIR` is not written to the user environment

### Requirement: User-environment writes are recorded and reversible

Before first writing a name, repair SHALL record its previous value and type (or absence) in `wiring.local.json` beside the machine-local managed configuration. `managed wiring remove` SHALL restore each recorded value only when the current value still equals what Helm wrote, and SHALL report the name as `conflict` and leave it unchanged otherwise. Repair SHALL be idempotent and SHALL remove an owned value that the configuration no longer produces.

#### Scenario: Remove restores the previous value

- **WHEN** `npm_config_cache` was `D:\npm` before repair and the user runs `managed wiring remove`
- **THEN** `npm_config_cache` is `D:\npm` again with its original type

#### Scenario: User changed a value after repair

- **WHEN** the user edits `SCCACHE_DIR` after repair and then runs remove
- **THEN** `SCCACHE_DIR` keeps the user's value and the report lists it as `conflict`

#### Scenario: Repeated repair changes nothing

- **WHEN** repair runs twice without configuration changes
- **THEN** the second run reports every item `ok` and writes nothing

### Requirement: Opt-in system-wide temp folder

`managed wiring repair --system-temp on` SHALL additionally write `TEMP` and `TMP` to the user environment pointing to a `user-temp` folder in the session location's temp area, SHALL create that folder with a pinned lease, and SHALL never plan the folder or its contents for cleanup. It SHALL be off by default and SHALL warn that programs cannot write temp files when that drive is missing at sign-in. `--system-temp off` SHALL restore the previous values.

#### Scenario: Turning system temp on and off

- **WHEN** the user runs repair with `--system-temp on` and later with `--system-temp off`
- **THEN** `TEMP`/`TMP` first point to the pinned `user-temp` folder and afterwards hold their previous values, and `managed plan` never lists the folder

### Requirement: Claude Code session hook

Repair SHALL install exactly one Helm-identified `SessionStart` command hook in the user's `~/.claude/settings.json` that runs in bash and appends `managed env --shell bash --producer claude-code` output, tied to Claude Code's process (`CLAUDE_PID`, falling back to the parent process) and the project folder, to `CLAUDE_ENV_FILE`. Install and remove SHALL change only Helm's entry, SHALL refuse a symlink, malformed JSON or a non-object root with a fix, and SHALL write atomically.

#### Scenario: Other hooks survive install and remove

- **WHEN** the settings file has other `SessionStart` and `PreToolUse` hooks and the user runs repair and then remove
- **THEN** the parsed file after remove equals the parsed file before repair

#### Scenario: Claude Code Bash tool gets a session folder

- **WHEN** the hook command runs with `CLAUDE_ENV_FILE` set and a repo folder
- **THEN** the file gains plain `export NAME='value'` lines for `TMP`, `TEMP`, `TMPDIR`, `HELM_SESSION_DIR`, `HELM_SESSION_ID` and the profile variables, and the session's lease records the Claude Code process

### Requirement: Wiring status shows what agents see

`helm-cli managed wiring status --json` SHALL report one item per piece of wiring — user environment, system temp, each installed shell's hook, the Claude Code hook, managed folders, and the `helm-cli` path — each with a state (`ok`, `missing`, `stale`, `conflict`, `unsupported`, `off`), target, plain detail and fix. For each user-environment variable it SHALL show the expected, persisted and current-process value and SHALL say that programs started before the change must be restarted when persisted and current differ. On Windows it SHALL start `powershell -NoProfile -NonInteractive` with a freshly built user environment and report which expected variables arrived. Status SHALL write nothing and create no session.

#### Scenario: Harness started before repair

- **WHEN** repair has written the user environment but the process running status started earlier
- **THEN** the user-environment item is `ok` for persisted values, shows the current-process gap, and tells the user to restart programs such as T3 Code

#### Scenario: Missing helm-cli

- **WHEN** a shell hook points to a `helm-cli` path that no longer exists
- **THEN** that hook item is `stale` with repair as the fix

### Requirement: Repair and remove for existing setups

`managed wiring repair` SHALL reapply every wiring item for the current managed configuration — user environment, shell hooks for installed shells (Windows PowerShell on Windows, PowerShell 7 when `pwsh` is found, bash when found), the Claude Code hook, and missing managed folders — and `managed wiring remove` SHALL undo every item Helm recorded. Both SHALL support `--dry-run` and `--json` and SHALL report each item's before and after state. `--only <item>` SHALL limit the run to named items.

#### Scenario: Setup created before this change

- **WHEN** a location was set up with auto-configure before wiring existed and the user runs repair
- **THEN** the user environment, shell hooks and Claude Code hook are installed and status reports every applicable item `ok`

### Requirement: Setup applies wiring

Adding a location with automatic tool setup SHALL preview and apply wiring: `config add-location --auto-configure-tools` SHALL run repair after saving the location (respecting `--dry-run`; `--no-wiring` skips it), and the desktop wizard SHALL show the dry-run items with a checkbox each — every item checked except system-wide temp — and apply the checked items after saving the location.

#### Scenario: CLI setup wires tools

- **WHEN** the user runs `managed config add-location main --path P --mode allocate --kinds all --auto-configure-tools`
- **THEN** the output includes the wiring report and status afterwards shows the user environment and hooks `ok`

### Requirement: Tool wiring in desktop and TUI settings

Desktop Settings → Managed Folders SHALL show a *Tool wiring* card in place of the *External shell hook* card, listing each status item with its state, detail and fix, and offering *Repair wiring* (shows the dry-run plan, then applies), *Remove all wiring* (confirmation) and *Check again*. The TUI managed settings SHALL offer the same status list and repair / remove actions with a confirmation prompt.

#### Scenario: Repair from desktop

- **WHEN** the user presses *Repair wiring* and confirms the preview
- **THEN** Helm runs repair and the card refreshes with the new states

### Requirement: Wiring sandbox for tests and trials

When `HELM_WIRING_SANDBOX` names a folder, every wiring store SHALL read and write files under that folder instead of the registry, shell profiles and `~/.claude/settings.json`, and the fresh-environment probe SHALL read the sandboxed user environment. The variable SHALL be documented in `.env.example`.

#### Scenario: Sandboxed repair leaves the machine untouched

- **WHEN** repair runs with `HELM_WIRING_SANDBOX` set
- **THEN** only files under the sandbox folder change

### Requirement: Disk protection works without routing

Enabling, checking, repairing or disabling Developer Storage SHALL NOT invoke wiring repair, install or remove hooks, allocate a managed temporary folder, change cache paths or write `TEMP`, `TMP`, `TMPDIR` or tool environment values. Hook status SHALL be separate from protection health. Explicit legacy wiring commands and the Advanced location wizard SHALL retain their opt-in behaviour.

#### Scenario: New machine
- **WHEN** a user protects a drive with no shell or agent integrations
- **THEN** scheduled discovery and approved recovery work in a profile-free environment and no new redirect appears

#### Scenario: Existing machine
- **WHEN** an upgrade detects existing shell hooks, Claude Code integration and redirected temp
- **THEN** the protection preview shows those settings without changing them or treating their presence as proof of cleanup

### Requirement: Retiring optional routing is separate and reversible

Helm SHALL offer a separate preview and confirmation to remove selected Helm-owned hooks or restore previous environment values. It SHALL preserve user edits, explain conflicts and restart needs and leave files in place. A pinned shared temp folder and its contents SHALL remain protected.

#### Scenario: User changed a variable
- **WHEN** a user confirms removal after changing one of the recorded cache variables
- **THEN** Helm preserves the changed value, removes only selected unchanged Helm-owned settings and reports any applications that need restarting
